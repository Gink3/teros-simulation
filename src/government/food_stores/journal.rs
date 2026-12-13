use super::*;
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub(super) enum Change{CollectiveDeposit{intent:collective::deposits::Intent,after:Stock,pool_after:Option<Pool>},CollectiveBallot{intent:collective::VoteIntent},Deposit{intent:Intent,after:Stock,pool_after:Option<Pool>},Delivery{intent:delivery::Intent,after:Pool,receiver:incoming::Incoming},Decay{before:Pool,after:Pool,previous:i64,previous_sha256:String,#[serde(default,skip_serializing_if="Option::is_none")]storage:Option<super::storage::Step>}}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub(super) struct Envelope{pub version:u32,pub world:String,pub change:Change,pub source:Value}
fn stripped(r:&Value)->Value{let mut r=r.clone();if let Some(o)=r["data"].as_object_mut(){o.remove("archive_evidence");}canonical(&r)}
pub(super) fn draw(seed:i64,actor:&str,polity:&str,d:i64,counter:i64,options:&Value)->Result<(usize,String),Error>{
    if counter<0{return Err(Error::Proof);}counter.checked_add(1).ok_or(Error::Overflow)?;let opts=options.as_object().ok_or(Error::Proof)?;if opts.len()!=2{return Err(Error::Proof);}
    let a=number(&options["give"])?;let b=number(&options["keep"])?;let total=a.checked_add(b).ok_or(Error::Overflow)?;if total==0{return Err(Error::NoPreference);}
    let draw=crate::geography::roll(seed,actor,&format!("public-food/{polity}/{d}/{counter}"),usize::try_from(total).map_err(|_|Error::Overflow)?);
    Ok((draw,if i64::try_from(draw).map_err(|_|Error::Overflow)?<a{"give"}else{"keep"}.into()))
}
fn intent_check(p:&Intent)->Result<i64,Error>{
    p.owner.check().map_err(Error::Owner)?;let d=&p.decision;let day=d["day"].as_i64().filter(|n|*n>=0).ok_or(Error::Proof)?;let c=&d["public_food_context"];
    let seed=c["seed"].as_i64().ok_or(Error::Proof)?;let count=c["counter"].as_i64().ok_or(Error::Proof)?;let(draw,chosen)=draw(seed,&p.actor.id,&p.authority.polity,day,count,&d["options"])?;
    if p.owner.municipality()!=Some(&p.authority)||p.authority.world!=p.owner.world||p.authority.observed_day!=day||p.authority.settlement!=p.owner.store||p.quantity<1||p.retained_meals<1
        ||!p.owner.members.contains(&p.actor)||day.checked_sub(p.actor.born_day).map_or(true,|n|n<16*365)
        ||d["id"]!=format!("{}/public-food/{}/{}/{day}",p.authority.world,p.authority.polity,p.actor.id)||d["action"]!="public_food_contribution"||d["chosen"]!=chosen||d["accepted"]!=true||d["actor_id"]!=p.actor.id||d["actor_name"]!=p.actor.name
        ||d["group_id"]!=p.authority.polity||d["group_name"]!=p.authority.polity_name||d["member_ids"]!=json!([p.actor.id])||c["model"]!=MODEL||c["polity"]!=p.authority.polity||c["location"]!=p.owner.store||c["quantity_cap"]!=p.quantity||c["retained_meals"]!=p.retained_meals||c["draw"]!=json!(draw){return Err(Error::Proof);}
    p.stock.check(day)?;p.stock.release(p.quantity,p.retained_meals)?;if p.stock.population!=p.owner.members.len()as i64{return Err(Error::Proof);}
    if let Some(pool)=&p.pool{pool.check()?;if pool.world!=p.owner.world||pool.polity!=p.authority.polity||pool.location!=p.owner.store||pool.last_day>day||pool.food>0&&pool.last_day!=day{return Err(Error::Proof);}}
    Ok(day)
}
pub(super) fn decay_effects(before:&Pool,after:&Pool,storage:Option<&super::storage::Step>)->Result<Value,Error>{
    let spoiled=after.spoiled.checked_sub(before.spoiled).filter(|n|*n>=0).ok_or(Error::Proof)?;
    let mut effects=json!({"food_spoiled":spoiled,"labor":0,"source":"food held by the named municipality; ordinary storage decay"});
    if storage.is_some(){
        let routine=before.decay(after.last_day)?;
        let overflow=after.spoiled.checked_sub(routine.spoiled).filter(|n|*n>=0).ok_or(Error::Proof)?;
        effects["storage_overflow"]=json!(overflow);
        effects["source"]=json!("food held by the named municipality; storage decay and shared capacity overflow");
    }Ok(effects)
}
fn envelope(row:&Value)->Result<Envelope,Error>{
    let e:Envelope=serde_json::from_value(row["data"]["public_food_event"].clone()).map_err(|_|Error::Proof)?;
    if row["data"][MARKER]!=MODEL||row["domain"]!="public_food"||e.version!=1||e.world.is_empty(){return Err(Error::Proof);}
    match &e.change{
        Change::CollectiveDeposit{intent,after,pool_after}=>collective::deposits::validate_event(row,&e,intent,after,pool_after)?,
        Change::CollectiveBallot{intent}=>collective::validate_event(row,&e,intent)?,
        Change::Deposit{intent,after,pool_after}=>{
            let day=intent_check(intent)?;let at=day.checked_mul(crate::DAY).ok_or(Error::Overflow)?;let parent=e.source["id"].as_i64().ok_or(Error::Proof)?;let d=&intent.decision;let q=if d["chosen"]=="give"{intent.quantity}else{0};
            let p=intent.pool.clone().unwrap_or_else(||Pool::empty(&e.world,&intent.authority.polity,&intent.owner.store,day)).deposit(q,day)?;
            if e.world!=intent.authority.world||*after!=intent.stock.release(q,intent.retained_meals)?||*pool_after!=if q>0||intent.pool.is_some(){Some(p)}else{None}
                ||e.source["at"]!=at||e.source["cause"]!="public_food_choice"||e.source["subject"]!=intent.authority.polity||e.source["location"]!=json!(intent.owner.chunk)||e.source["data"]["attribution"]!=row["data"]["attribution"]
                ||!crate::history::valid_event(&e.source,at,parent)||e.source["domain"]!="decision"||e.source["kind"]!="public_food_contribution"||e.source["data"]["action_id"]!=d["id"]||e.source["data"]["decision"]!=*d||e.source["data"]["public_food_commitment"]!=hash(&json!(e.change))
                ||row["kind"]!="public_food_contribution"||row["subject"]!=intent.authority.polity||row["at"]!=at||row["location"]!=json!(intent.owner.chunk)||row["cause"]!=format!("history/{parent}")||row["data"]["action_id"]!=d["id"]||row["id"].as_i64().map_or(true,|n|n<=parent)
                ||row["data"]["effects"]!=json!({"labor":1,"food_transferred":q})||row["data"]["attribution"]!=json!({"actor_id":intent.actor.id,"actor_name":intent.actor.name,"group_id":intent.authority.polity,"group_name":intent.authority.polity_name}){return Err(Error::Proof);}
        },
        Change::Delivery{intent,after,receiver}=>delivery::validate_event(row,&e,intent,after,receiver)?,
        Change::Decay{before,after,previous,previous_sha256,storage}=>{
            before.check()?;let d=after.last_day;let at=d.checked_mul(crate::DAY).ok_or(Error::Overflow)?;
            if e.world!=before.world||*after!=if let Some(storage)=storage{storage.apply(before,d)?}else{before.decay(d)?}||!e.source.is_null()||*previous<1||previous_sha256.len()!=64||!previous_sha256.bytes().all(|c|c.is_ascii_hexdigit())
                ||row["kind"]!="public_food_decay"||row["subject"]!=before.polity||row["at"]!=at||row["cause"]!=format!("history/{previous}")||row["id"].as_i64().map_or(true,|n|n<=*previous)||row["data"].get("action_id").is_some()
                ||row["data"]["effects"]!=decay_effects(before,after,storage.as_ref())?{return Err(Error::Proof);}
        },
    }Ok(e)
}
pub(crate) fn event_valid(row:&Value)->bool{row["data"].get(MARKER).is_none()||envelope(row).is_ok()}
pub(super) fn declare(w:&mut Value,d:i64,seq:i64,storage:Option<super::storage::Activation>)->Result<(),Error>{
    if w["setting_history"]["municipal_food_grants_model"].get(FIELD).is_some(){return Ok(());}
    let decl=Declaration{version:1,model:MODEL.into(),world:s(&w["society"]["world"]).into(),started_day:d,first_sequence:seq,storage,delivery:None,collective:None};super::super::food_grants::attach_public_food(w,decl).map_err(|_|Error::History)
}
pub(super) fn load(w:&Value)->Result<Book,Error>{
    let _scope=crate::profiling::scope("public_food.replay");let grants=food_grants::load(w).map_err(|_|Error::History)?;
    let d=day(w)?;let h=&w["setting_history"];let rows=crate::chronicle::rows(h).map_err(|_|Error::History)?;let index:BTreeMap<_,_>=rows.iter().filter_map(|r|r["id"].as_i64().map(|id|(id,r))).collect();if rows.len()!=index.len(){return Err(Error::History);}
    let mut b=Book{world:s(&w["society"]["world"]).into(),pools:BTreeMap::new(),given:BTreeMap::new(),actions:BTreeSet::new(),used:BTreeMap::new(),received:BTreeMap::new(),collective:collective::BallotBook::default()};let mut last=BTreeMap::<String,(i64,String)>::new();let mut first=true;let mut first_delivery=true;let mut first_collective=true;
    let delivery_decl=declaration(h).and_then(|d|d.delivery);
    let collective_decl=declaration(h).and_then(|d|d.collective);
    let notices=if delivery_decl.is_some(){Some(super::super::food_notices::load_in(w,&grants).map_err(Error::Notice)?)}else{None};
    for row in &rows{
        if row["data"].get(MARKER).is_none(){continue;}let e=envelope(row)?;let id=row["id"].as_i64().ok_or(Error::Proof)?;if e.world!=b.world||!event_declared(row,h){return Err(Error::Proof);}
        if first{let decl:Declaration=serde_json::from_value(h["municipal_food_grants_model"][FIELD].clone()).map_err(|_|Error::Proof)?;if id!=decl.first_sequence||row["at"]!=decl.started_day*crate::DAY{return Err(Error::Proof);}first=false;}
        match &e.change{
            Change::CollectiveDeposit{intent,after,pool_after}=>{
                let parent=e.source["id"].as_i64().ok_or(Error::Proof)?;
                if first_collective||super::storage::expected(h,id,row["at"].as_i64().ok_or(Error::Proof)?)?!=Some(intent.storage().clone())
                    ||stripped(index.get(&parent).ok_or(Error::Source)?)!=stripped(&e.source)||!b.actions.insert(s(&intent.decision["id"]).into()){return Err(Error::Proof);}
                intent.bind(w,&rows,parent,&b)?;let(_,_,q)=intent.transition()?;
                b.collective.close(&intent.proposal.id,id,&intent.actor.id,q)?;b.given.insert(intent.proposal.owners.authority.settlement.clone(),after.given);
                if let Some(p)=pool_after{b.pools.insert(p.polity.clone(),p.clone());if q>0{last.insert(p.polity.clone(),(id,hash(&stripped(row))));}}
            },
            Change::CollectiveBallot{intent}=>{
                let parent=e.source["id"].as_i64().ok_or(Error::Proof)?;let decl=collective_decl.as_ref().ok_or(Error::Proof)?;
                if first_collective{if id!=decl.first_sequence||row["at"]!=decl.started_day.checked_mul(crate::DAY).ok_or(Error::Overflow)?{return Err(Error::Proof);}first_collective=false;}
                if super::storage::expected(h,id,row["at"].as_i64().ok_or(Error::Proof)?)?!=Some(intent.storage().clone())
                    ||stripped(index.get(&parent).ok_or(Error::Source)?)!=stripped(&e.source)||!b.actions.insert(s(&intent.decision["id"]).into()){return Err(Error::Proof);}
                b.collective.record(w,&rows,parent,id,intent)?;
            },
            Change::Deposit{intent,after,pool_after}=>{
                let parent=e.source["id"].as_i64().ok_or(Error::Proof)?;
                if intent.storage!=super::storage::expected(h,id,row["at"].as_i64().ok_or(Error::Proof)?)?{return Err(Error::Proof);}
                if stripped(index.get(&parent).ok_or(Error::Source)?)!=stripped(&e.source)||!b.actions.insert(s(&intent.decision["id"]).into())||intent.pool.as_ref()!=b.pools.get(&intent.authority.polity)||intent.stock.given!=*b.given.get(&intent.owner.store).unwrap_or(&0){return Err(Error::Proof);}
                intent.owner.bind(h,&rows,parent).map_err(Error::Owner)?;crate::residents::food_aid::stores::bind_own_meal(w,&intent.owner.store,&intent.stock.meal,&rows).map_err(Error::Owner)?;
                b.given.insert(intent.owner.store.clone(),after.given);
                if let Some(p)=pool_after{b.pools.insert(p.polity.clone(),p.clone());if intent.decision["chosen"]=="give"{last.insert(p.polity.clone(),(id,hash(&stripped(row))));}}
            },
            Change::Delivery{intent,after,receiver}=>{
                let parent=e.source["id"].as_i64().ok_or(Error::Proof)?;
                let decl=delivery_decl.as_ref().ok_or(Error::Proof)?;
                if first_delivery{if id!=decl.first_sequence||row["at"]!=decl.started_day.checked_mul(crate::DAY).ok_or(Error::Overflow)?{return Err(Error::Proof);}first_delivery=false;}
                if super::storage::expected(h,id,row["at"].as_i64().ok_or(Error::Proof)?)?!=Some(intent.storage().clone())
                    ||stripped(index.get(&parent).ok_or(Error::Source)?)!=stripped(&e.source)||!b.actions.insert(s(&intent.decision["id"]).into()){return Err(Error::Proof);}
                intent.bind(w,&rows,parent,&grants,notices.as_ref().ok_or(Error::Proof)?,&b)?;
                let(_,_,used)=intent.transition()?;let q=used-intent.used;
                if q>0{b.used.insert(intent.grant.clone(),used);b.received.insert(receiver.key(),receiver.received());last.insert(after.polity.clone(),(id,hash(&stripped(row))));}
                b.pools.insert(after.polity.clone(),after.clone());
            },
            Change::Decay{before,after,previous,previous_sha256,storage}=>{
                if storage.as_ref().map(|s|s.activation().clone())!=super::storage::expected(h,id,row["at"].as_i64().ok_or(Error::Proof)?)?{return Err(Error::Proof);}
                if let Some(step)=storage{let already=b.pools.values().filter(|p|p.location==before.location&&p.polity!=before.polity&&p.last_day==after.last_day).try_fold(0_i64,|n,p|n.checked_add(p.food).ok_or(Error::Overflow))?;step.recheck(w,&before.location,after.last_day,already)?;}
                if row["location"]!=index.get(previous).ok_or(Error::Source)?["location"]||b.pools.get(&before.polity)!=Some(before)||last.get(&before.polity)!=Some(&(*previous,previous_sha256.clone())){return Err(Error::Source);}b.pools.insert(after.polity.clone(),after.clone());last.insert(after.polity.clone(),(id,hash(&stripped(row))));
            },
        }
    }
    let declared=h["municipal_food_grants_model"].get(FIELD).is_some();let stored=w["society"]["institutions"].get("food_stores");
    if first&&declared||!declared&&stored.is_some()||delivery_decl.is_some()&&first_delivery||collective_decl.is_some()&&first_collective{return Err(Error::Proof);}
    if declared&&stored!=Some(&json!(b.pools)){return Err(Error::Proof);}
    for p in b.pools.values(){if p.food==0&&p.last_day<=d{continue;}if p.last_day!=d&&!(w["regional_graph"]["day_work"]["stage"]==0&&p.last_day==w["regional_graph"]["simulation_day"].as_i64().unwrap_or(-1)){return Err(Error::Frame);}}
    for t in array(&w["regional_graph"]["sites"]){if count(t,"public_food_given")?!=*b.given.get(s(&t["id"])).unwrap_or(&0)||t.get("public_food_given").is_some()&&!declared{return Err(Error::Proof);}}
    if b.given.keys().any(|id|town(w,id).is_err()){return Err(Error::Proof);}
    let mut targets=BTreeSet::new();
    for t in array(&w["regional_graph"]["sites"]){
        let key=format!("settlement/{}",s(&t["id"]));targets.insert(key.clone());
        if count(t,"public_food_received")?!=*b.received.get(&key).unwrap_or(&0)||t.get("public_food_received").is_some()&&delivery_decl.is_none(){return Err(Error::Proof);}
    }
    if let Some(parties)=w["society"]["frontier"]["parties"].as_object(){for(id,p)in parties{
        let key=format!("household/{id}");targets.insert(key.clone());let received=count(&p["ledger"],"public_food_received")?;
        if received!=*b.received.get(&key).unwrap_or(&0)||received>count(&p["ledger"],"received_food")?||p["ledger"].get("public_food_received").is_some()&&delivery_decl.is_none(){return Err(Error::Proof);}
    }}
    if b.received.keys().any(|key|!targets.contains(key)){return Err(Error::Proof);}Ok(b)
}
pub(super) fn advance(w:&mut Value,d:i64)->Result<(),Error>{
    let b=super::load(w)?;if day(w)?!=d||w["regional_graph"]["day_work"]["stage"]!=0{return Err(Error::Frame);}
    if b.pools.values().all(|p|p.food==0||p.last_day==d){return Ok(());}
    let rows=crate::chronicle::rows(&w["setting_history"]).map_err(|_|Error::History)?;
    let mut allocated=BTreeMap::<String,i64>::new();
    for p in b.pools.values(){
        if p.food==0||p.last_day==d{continue;}let step=super::storage::step(w,&b,p,d,*allocated.get(&p.location).unwrap_or(&0))?;let after=if let Some(s)=&step{s.apply(p,d)?}else{p.decay(d)?};let n=allocated.entry(p.location.clone()).or_default();*n=n.checked_add(after.food).ok_or(Error::Overflow)?;
        let previous=rows.iter().rev().find(|r|r["data"][MARKER]==MODEL&&r["subject"]==p.polity&&(r["kind"]=="public_food_decay"||r["data"]["effects"]["food_transferred"].as_i64().is_some_and(|n|n>0))).ok_or(Error::Source)?;
        let effects=decay_effects(p,&after,step.as_ref())?;let parent=previous["id"].as_i64().ok_or(Error::Source)?;let change=Change::Decay{before:p.clone(),after:after.clone(),previous:parent,previous_sha256:hash(&stripped(previous)),storage:step};let e=Envelope{version:1,world:b.world.clone(),change,source:Value::Null};
        let next=w["setting_history"]["sequence"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;let location=town(w,&p.location)?["chunk"].clone();
        let id=crate::history::record(w,"public_food","public_food_decay",&p.polity,json!({(MARKER):MODEL,"public_food_event":e,"effects":effects}),d,&format!("history/{parent}"),location);
        if id!=next||w["rust_execution"].get("error").is_some(){return Err(poison(w,Error::History));}w["society"]["institutions"]["food_stores"][&p.polity]=json!(after);
    }super::load(w)?;Ok(())
}
