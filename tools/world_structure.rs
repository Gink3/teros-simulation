//! Bounded JSON-meaning witness, not a simulation or semantic world validator.
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fmt, fs::File, io::{self, BufReader, BufWriter, Read, Write},
    os::unix::net::UnixStream, thread, time::Instant};
use teros_simulation::native_document::NativeDocument;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Node { hash: [u8; 32], nodes: u64, entries: u64, strings: u64 }
fn hex(bytes: &[u8]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }
impl Node {
    fn leaf(tag: u8, bytes: &[u8], strings: u64) -> Self {
        let mut hash=Sha256::new(); hash.update([tag]); hash.update((bytes.len() as u64).to_le_bytes()); hash.update(bytes);
        Self { hash:hash.finalize().into(),nodes:1,entries:0,strings }
    }
    fn report(&self) -> Value {
        json!({"sha256":hex(&self.hash),"value_nodes":self.nodes,
            "object_entries":self.entries,"utf8_string_and_key_bytes":self.strings})
    }
    fn add(&mut self, other: &Self) -> Result<(), &'static str> {
        self.nodes=self.nodes.checked_add(other.nodes).ok_or("node counter overflow")?;
        self.entries=self.entries.checked_add(other.entries).ok_or("entry counter overflow")?;
        self.strings=self.strings.checked_add(other.strings).ok_or("string counter overflow")?;
        Ok(())
    }
}
type Fields = BTreeMap<Vec<String>, Node>;
struct Seed<'a> { path: Option<Vec<String>>, fields: &'a mut Fields,
    canonical_file:bool, converted:&'a mut u64 }
impl<'de> DeserializeSeed<'de> for Seed<'_> {
    type Value=Node;
    fn deserialize<D:de::Deserializer<'de>>(self,d:D)->Result<Node,D::Error>{d.deserialize_any(self)}
}
impl<'de> Visitor<'de> for Seed<'_> {
    type Value=Node;
    fn expecting(&self,f:&mut fmt::Formatter)->fmt::Result{f.write_str("a complete JSON value")}
    fn visit_unit<E:de::Error>(self)->Result<Node,E>{Ok(Node::leaf(b'N',&[],0))}
    fn visit_bool<E:de::Error>(self,v:bool)->Result<Node,E>{Ok(Node::leaf(b'B',&[u8::from(v)],0))}
    fn visit_u64<E:de::Error>(self,v:u64)->Result<Node,E>{Ok(Node::leaf(b'U',&v.to_le_bytes(),0))}
    fn visit_i64<E:de::Error>(self,v:i64)->Result<Node,E>{
        if v>=0 {self.visit_u64(v as u64)}else{Ok(Node::leaf(b'I',&v.to_le_bytes(),0))}
    }
    fn visit_f64<E:de::Error>(self,v:f64)->Result<Node,E>{
        if !v.is_finite(){return Err(E::custom("nonfinite JSON number"));}
        // Existing FILE-load normalization, never the exact runtime-value rule.
        if self.canonical_file && v.fract()==0.0 && v.abs()<=9_007_199_254_740_991.0 {
            *self.converted=self.converted.checked_add(1).ok_or_else(||E::custom("normalization counter overflow"))?;
            return self.visit_i64(v as i64);
        }
        Ok(Node::leaf(b'F',&v.to_bits().to_le_bytes(),0))
    }
    fn visit_str<E:de::Error>(self,v:&str)->Result<Node,E>{Ok(Node::leaf(b'S',v.as_bytes(),v.len() as u64))}
    fn visit_string<E:de::Error>(self,v:String)->Result<Node,E>{self.visit_str(&v)}
    fn visit_seq<A:SeqAccess<'de>>(self,mut seq:A)->Result<Node,A::Error>{
        let mut hash=Sha256::new();hash.update(b"A");
        let mut node=Node{hash:[0;32],nodes:1,entries:0,strings:0};let mut count=0u64;
        while let Some(child)=seq.next_element_seed(Seed{path:None,fields:self.fields,
            canonical_file:self.canonical_file,converted:self.converted})? {
            hash.update(child.hash);node.add(&child).map_err(de::Error::custom)?;
            count=count.checked_add(1).ok_or_else(||de::Error::custom("array counter overflow"))?;
        }
        hash.update(count.to_le_bytes());node.hash=hash.finalize().into();Ok(node)
    }
    fn visit_map<A:MapAccess<'de>>(self,mut map:A)->Result<Node,A::Error>{
        let mut children=BTreeMap::new();
        while let Some(key)=map.next_key::<String>()? {
            let path=self.path.as_ref().map(|path|{let mut next=path.clone();next.push(key.clone());next});
            if let Some(path)=&path {self.fields.retain(|stored,_|!stored.starts_with(path));}
            let nested=path.as_ref().filter(|path|path.len()<2).cloned();
            let child=map.next_value_seed(Seed{path:nested,fields:self.fields,
                canonical_file:self.canonical_file,converted:self.converted})?;
            if let Some(path)=path {self.fields.insert(path,child.clone());}
            // Match serde_json::Value's last-key-wins decoded object semantics.
            children.insert(key,child);
        }
        let mut hash=Sha256::new();hash.update(b"O");
        let mut node=Node{hash:[0;32],nodes:1,entries:children.len() as u64,strings:0};
        for (key,child) in &children {
            hash.update((key.len() as u64).to_le_bytes());hash.update(key.as_bytes());hash.update(child.hash);
            node.strings=node.strings.checked_add(key.len() as u64).ok_or_else(||de::Error::custom("key counter overflow"))?;
            node.add(child).map_err(de::Error::custom)?;
        }
        hash.update((children.len() as u64).to_le_bytes());node.hash=hash.finalize().into();Ok(node)
    }
}
struct Meter<R> { inner:R, hash:Sha256, bytes:u64 }
impl<R:Read> Read for Meter<R> {
    fn read(&mut self,buf:&mut[u8])->io::Result<usize>{
        let n=self.inner.read(buf)?;self.hash.update(&buf[..n]);
        self.bytes=self.bytes.checked_add(n as u64).ok_or_else(||io::Error::new(io::ErrorKind::Other,"input counter overflow"))?;Ok(n)
    }
}
struct Structure { node:Node, fields:Fields, bytes:u64, raw_sha256:String,converted:u64 }
fn streamed<R:Read>(reader:R,buffer:usize,canonical_file:bool)->Result<Structure,String>{
    let mut meter=Meter{inner:reader,hash:Sha256::new(),bytes:0};let mut fields=Fields::new();
    let mut converted=0u64;
    let mut parser=serde_json::Deserializer::from_reader(BufReader::with_capacity(buffer,&mut meter));
    let node=Seed{path:Some(vec![]),fields:&mut fields,canonical_file,converted:&mut converted}
        .deserialize(&mut parser).map_err(|e|e.to_string())?;
    parser.end().map_err(|e|e.to_string())?;drop(parser);
    Ok(Structure{node,fields,bytes:meter.bytes,raw_sha256:hex(&meter.hash.finalize()),converted})
}
fn exported<T:serde::Serialize>(value:&T)->Result<Structure,String>{
    // The owner stays on this thread: native serialization's context/ownership
    // never moves to the reader thread. The socket bounds queued export bytes.
    let (writer,reader)=UnixStream::pair().map_err(|e|e.to_string())?;
    let mut writer=BufWriter::with_capacity(256*1024,writer);
    let worker=thread::spawn(move||streamed(reader,256*1024,false));
    let result=serde_json::to_writer(&mut writer,value).map_err(|e|e.to_string())
        .and_then(|_|writer.flush().map_err(|e|e.to_string()));drop(writer);
    let structure=worker.join().map_err(|_|"structural reader thread panicked")?;
    result?;structure
}
fn report(mode:&str,path:&str)->Result<Value,String>{
    let started=Instant::now();let (structure,input,storage)=match mode {
        "stream"|"canonical-stream"=>{
            let r=streamed(File::open(path).map_err(|e|e.to_string())?,256*1024,mode=="canonical-stream")?;
            let input=json!({"bytes":r.bytes,"sha256":r.raw_sha256});(r,input,Value::Null)
        },
        "native"=>{
            let(owner,stats)=NativeDocument::read_hashed(File::open(path).map_err(|e|e.to_string())?)?;
            let before=owner.storage_report();let r=exported(&owner)?;let after=owner.storage_report();
            (r,json!({"bytes":stats.bytes,"sha256":stats.sha256}),json!({"before":before,"after":after}))
        },
        "plain"|"canonical-plain"|"native-value"=>{
            let mut meter=Meter{inner:File::open(path).map_err(|e|e.to_string())?,hash:Sha256::new(),bytes:0};
            let mut value:Value=serde_json::from_reader(BufReader::with_capacity(256*1024,&mut meter)).map_err(|e|e.to_string())?;
            let input=json!({"bytes":meter.bytes,"sha256":hex(&meter.hash.finalize())});
            if mode=="canonical-plain" {teros_simulation::util::canonicalize_in_place(&mut value);}
            if mode=="native-value" {
                let owner=NativeDocument::from_value(value);let before=owner.storage_report();
                let r=exported(&owner)?;let after=owner.storage_report();(r,input,json!({"before":before,"after":after}))
            }else{(exported(&value)?,input,Value::Null)}
        },
        _=>return Err("Mode must be stream, canonical-stream, native, plain, canonical-plain or native-value".into()),
    };
    if input["bytes"]!=std::fs::metadata(path).map_err(|e|e.to_string())?.len(){return Err("Complete input not consumed".into());}
    let fields:Vec<_>=structure.fields.iter().map(|(path,node)|json!({"path":path,"structure":node.report()})).collect();
    let boundary=if ["native","canonical-stream","canonical-plain"].contains(&mode){"existing_file_load_canonical_v1"}else{"exact_decoded_runtime_value"};
    Ok(json!({"kind":"teros_json_structure_witness","format_version":2,
        "algorithm":"sha256_typed_json_tree_v1","mode":mode,"input":path,"input_stats":input,
        "tool_source_sha256":hex(&Sha256::digest(include_bytes!("world_structure.rs"))),
        "analysis_build":teros_simulation::capabilities::report()["build"],
        "structure":structure.node.report(),"fields":fields,"native_storage":storage,
        "comparison_boundary":boundary,"witness_converted_float_tokens":structure.converted,
        "observed_stream_bytes":structure.bytes,"observed_stream_sha256":structure.raw_sha256,
        "read_export_digest_seconds":started.elapsed().as_secs_f64(),
        "limits":"Every decoded JSON value/key is included. Objects sort decoded keys and apply last-key-wins; arrays preserve order. Exact mode distinguishes integral floats and negative zero from integers. Native FILE reading and explicit canonical modes use the established util::canonicalize_in_place boundary: safe integral floats, including negative zero, become integers. This is not a new rule or an exact raw-type certificate. Raw/plain/native-value modes retain decoded runtime representations. Witness conversion counts refer only to its stream visitor, including discarded duplicate tokens, not loader internals. Whitespace and string escape spelling are not meaning. Streams retain per-object key/digest maps, not complete array/history values. Native export uses a bounded socket, never writes a world. No semantic validation, simulation, actor/stock/rule mutation, ordinary execution parity or performance claim."}))
}
fn main(){
    let args:Vec<_>=std::env::args().collect();
    let result=if args.len()==3{report(&args[1],&args[2])}else{Err("Usage: world_structure MODE WHOLE_WORLD.json".into())};
    match result{Ok(r)=>println!("{}",serde_json::to_string_pretty(&r).unwrap()),Err(e)=>{eprintln!("WORLD_STRUCTURE_ERROR {e}");std::process::exit(1)}}
}

#[cfg(test)]mod tests{
    use super::*;
    fn digest(text:&str,buffer:usize)->Structure{streamed(text.as_bytes(),buffer,false).unwrap()}
    #[test]fn every_rich_value_matches_plain_and_native_export(){
        let text=r#"{"extension":{"a/b":[null,true,false,0,-1,1.0,-0.0,1.25,18446744073709551615],"a.b":"ö\u0000雪","escaped":"\uD834\uDD1E"},"setting_history":{"snapshots":[]}}"#;
        let value:Value=serde_json::from_str(text).unwrap();let owner=NativeDocument::from_value(value.clone());
        let plain=exported(&value).unwrap();let native=exported(&owner).unwrap();
        for buffer in [1,2,3,7,256,262144]{let original=digest(text,buffer);assert_eq!(original.node,plain.node);assert_eq!(original.node,native.node);assert_eq!(original.fields,plain.fields);assert_eq!(original.fields,native.fields);}
    }
    #[test]fn unknown_values_types_keys_and_array_order_change_the_digest(){
        let base=digest(r#"{"unknown":{"values":[1,2],"float":1.0,"zero":-0.0},"name":"é"}"#,7).node;
        for changed in [r#"{"unknown":{"values":[2,1],"float":1.0,"zero":-0.0},"name":"é"}"#,
            r#"{"unknown":{"values":[1,2],"float":1,"zero":-0.0},"name":"é"}"#,
            r#"{"unknown":{"values":[1,2],"float":1.0,"zero":0.0},"name":"é"}"#,
            r#"{"unknown":{"values":[1,2],"float":1.0,"zero":-0.0},"name":"e"}"#,
            r#"{"unknown":{"values":[1,2],"float":1.0,"zero":-0.0},"other":"é"}"#,
            r#"{"unknown":{"values":[1,2],"float":1.0,"zero":-0.0,"extra":null},"name":"é"}"#]{assert_ne!(digest(changed,7).node.hash,base.hash);}
    }
    #[test]fn object_order_escapes_and_duplicate_keys_match_value_semantics(){
        let texts=[r#"{"b":true,"a":"雪"}"#,r#" { "a": "\u96ea", "b": true } "#,r#"{"a":"old","b":true,"a":"雪"}"#,r#"{"a":{"stale":9},"b":true,"a":"雪"}"#];
        let expected=digest(texts[0],2);
        for text in texts{let value:Value=serde_json::from_str(text).unwrap();let actual=digest(text,1);assert_eq!(actual.node,expected.node);assert_eq!(actual.fields,expected.fields);assert_eq!(exported(&value).unwrap().node,expected.node);}
        let empty=["null","false","0","0.0","\"\"","[]","{}"];
        let hashes:std::collections::BTreeSet<_>=empty.into_iter().map(|text|digest(text,1).node.hash).collect();assert_eq!(hashes.len(),empty.len());
    }
    #[test]fn trailing_or_truncated_documents_are_not_certified(){
        for text in ["{} []","{\"x\":1","[1,2,]","{\"x\":NaN}","{\"x\":1e9999}"]{assert!(streamed(text.as_bytes(),2,false).is_err());}
        let r=digest(r#"{"a":[1,true,null,"ö"],"b":{"c":"text"}}"#,1);assert_eq!(r.node.nodes,8);assert_eq!(r.node.entries,3);assert_eq!(r.node.strings,9);
        let dotted=digest(r#"{"a.b":1,"a":{"b":2}}"#,3);assert!(dotted.fields.contains_key(&vec!["a.b".into()]));assert!(dotted.fields.contains_key(&vec!["a".into(),"b".into()]));
    }
    #[test]fn raw_runtime_and_existing_file_load_boundaries_are_separate(){
        let text=r#"{"world":"w","unknown":[1.0,-0.0,-2.0,9007199254740991.0,9007199254740992.0,-9007199254740992.0,2.5,18446744073709551615,true,"1.0"],"setting_history":{"snapshots":[]}}"#;
        let raw=digest(text,1);let canonical=streamed(text.as_bytes(),3,true).unwrap();
        assert_eq!(raw.converted,0);assert_eq!(canonical.converted,4);assert_ne!(raw.node.hash,canonical.node.hash);
        let original:Value=serde_json::from_str(text).unwrap();let mut expected=original.clone();
        teros_simulation::util::canonicalize_in_place(&mut expected);
        let ordinary=exported(&expected).unwrap();assert_eq!(canonical.node,ordinary.node);assert_eq!(canonical.fields,ordinary.fields);
        let (file_owner,_)=NativeDocument::read_hashed(text.as_bytes()).unwrap();let file=exported(&file_owner).unwrap();
        assert_eq!(file.node,canonical.node);assert_eq!(file.fields,canonical.fields);
        let runtime=exported(&NativeDocument::from_value(original)).unwrap();assert_eq!(runtime.node,raw.node);assert_eq!(runtime.fields,raw.fields);
    }
}
