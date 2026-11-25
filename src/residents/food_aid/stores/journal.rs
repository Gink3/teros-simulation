use super::*;
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub(super) enum Change{Offer{intent:OfferIntent},Reply{intent:ReplyIntent,source_before:Stock,source_after:Stock,after:Receiver,outcome:String},Revoke{intent:RevokeIntent}}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub(super) struct Envelope{pub version:u32,pub world:String,pub change:Change,pub source:Value}
impl Change{
    pub(super) fn decision(&self)->&Value{match self{Self::Offer{intent}=>&intent.decision,Self::Reply{intent,..}=>&intent.decision,Self::Revoke{intent}=>&intent.decision}}
    pub(super) fn kind(&self)->&str{match self{Self::Offer{..}=>"offer",Self::Reply{..}=>"reply",Self::Revoke{..}=>"revoke"}}
    pub(super) fn key(&self)->&str{match self{Self::Offer{intent}=>&intent.terms.id,Self::Reply{intent,..}=>&intent.offer,Self::Revoke{intent}=>&intent.offer}}
    pub(super) fn opening(&self)->Option<i64>{match self{Self::Offer{..}=>None,Self::Reply{intent,..}=>Some(intent.opening),Self::Revoke{intent}=>Some(intent.opening)}}
    pub(super) fn work(&self,t:&Terms)->Value{let d=self.decision();json!({"kind":format!("store_food_{}",self.kind()),"location":if self.kind()=="reply"{&t.recipient}else{&t.owner.store},"workers":[d["actor_id"]]})}
    pub(super) fn effects(&self)->Value{let d=self.decision();match self{
        Self::Offer{..}=>json!({"labor":1,"communicated":d["chosen"]=="offer","food_transferred":0}),
        Self::Revoke{..}=>json!({"labor":1,"revoked":d["chosen"]=="revoke","food_transferred":0}),
        Self::Reply{intent,after,outcome,..}=>json!({"labor":1,"outcome":outcome,"food_transferred":after.account.food.checked_sub(intent.receiver.account.food).map_or(Value::Null,|n|json!(n))}),
    }}
}
pub(super) fn draw(seed:i64,actor:&str,offer:&str,day:i64,count:i64,kind:&str,options:&Value)->Result<(usize,String),Error>{
    if count<0{return Err(Error::Proof);}count.checked_add(1).ok_or(Error::Overflow)?;let names=match kind{"offer"=>["keep","offer"],"reply"=>["accept","decline"],"revoke"=>["keep","revoke"],_=>return Err(Error::Proof)};
    let opts=options.as_object().ok_or(Error::Proof)?;if opts.len()!=2{return Err(Error::Proof);}let mut total=0_i64;
    for k in names{total=total.checked_add(opts.get(k).and_then(Value::as_i64).filter(|n|*n>=0).ok_or(Error::Proof)?).ok_or(Error::Overflow)?;}
    if total==0{return Err(Error::NoPreference);}let roll=crate::geography::roll(seed,actor,&format!("store-food/{kind}/{offer}/{day}/{count}"),usize::try_from(total).map_err(|_|Error::Overflow)?);
    Ok((roll,if i64::try_from(roll).map_err(|_|Error::Overflow)?<opts[names[0]].as_i64().unwrap(){names[0]}else{names[1]}.into()))
}
fn selection(d:&Value,t:&Terms,kind:&str,opening:Option<i64>)->Result<(),Error>{
    let day=d["day"].as_i64().ok_or(Error::Proof)?;let ctx=&d["store_food_context"];let seed=ctx["seed"].as_i64().ok_or(Error::Proof)?;let count=ctx["counter"].as_i64().ok_or(Error::Proof)?;
    let actor=if kind=="reply"{&t.holder}else{&t.giver};let(draw,chosen)=draw(seed,&actor.id,&t.id,day,count,kind,&d["options"]).map_err(|e|if e==Error::NoPreference{Error::Proof}else{e})?;
    let(group,name)=if kind=="reply"{(&t.recipient,&t.recipient_name)}else{(&t.owner.household,&t.owner.household_name)};
    if day<t.day||day>t.expires||d["id"]!=format!("{}/store-food/{kind}/{}/{}/{day}",t.owner.world,t.id,actor.id)
        ||d["action"]!=format!("store_food_{kind}")||d["chosen"]!=chosen||d["accepted"]!=true||d["actor_id"]!=actor.id||d["actor_name"]!=actor.name||d["member_ids"]!=json!([actor.id])
        ||d["group_id"]!=*group||d["group_name"]!=*name||ctx["model"]!=MODEL||ctx["offer"]!=t.id||ctx["opening"]!=json!(opening)||ctx["draw"]!=json!(draw){return Err(Error::Proof);}Ok(())
}
fn envelope(row:&Value)->Result<Envelope,Error>{
    if row["domain"]!="household_store"||row["data"][MARKER]!=MODEL{return Err(Error::Proof);}
    let e:Envelope=serde_json::from_value(row["data"]["store_food_event"].clone()).map_err(|_|Error::Proof)?;
    if e.version!=1||e.world.is_empty(){return Err(Error::Proof);}let d=e.change.decision();let src=&e.source;let parent=src["id"].as_i64().ok_or(Error::Source)?;let at=d["day"].as_i64().and_then(|n|n.checked_mul(crate::DAY)).ok_or(Error::Overflow)?;
    if !crate::history::valid_event(src,at,parent)||src["domain"]!="decision"||src["kind"]!=d["action"]||src["cause"]!="store_food_choice"||src["at"]!=at||src["subject"]!=d["group_id"]
        ||src["data"]["store_food_commitment"]!=digest(&json!(e.change))||src["data"]["decision"]!=*d||src["data"]["action_id"]!=d["id"]||row["id"].as_i64().map_or(true,|n|n<=parent)||row["at"]!=at||row["location"]!=src["location"]||row["subject"]!=d["group_id"]
        ||row["kind"]!=format!("store_food_{}",e.change.kind())||row["cause"]!=format!("history/{parent}")||row["data"]["action_id"]!=d["id"]||row["data"]["effects"]!=e.change.effects()
        ||row["data"]["attribution"]!=json!({"actor_id":d["actor_id"],"actor_name":d["actor_name"],"group_id":d["group_id"],"group_name":d["group_name"]}){return Err(Error::Proof);}
    if let Change::Offer{intent}=&e.change{
        let t=&intent.terms;t.check()?;selection(d,t,"offer",None)?;intent.stock.check(t.day)?;
        if t.owner.world!=e.world||intent.stock.population!=t.owner.members.len()as i64||intent.stock.release(t)?.is_none()||row["data"]["work"]!=e.change.work(t)||row["location"]!=json!(t.owner.chunk){return Err(Error::Proof);}
    }else if e.change.opening().map_or(true,|n|n<1||n>=parent){return Err(Error::Proof);}
    Ok(e)
}
pub(crate) fn event_valid(row:&Value)->bool{row["data"].get(MARKER).is_none()||envelope(row).is_ok()}
impl Book{
    pub(super) fn apply(&mut self,e:&Envelope,receipt:i64)->Result<(),Error>{
        if e.world!=self.world||!self.actions.insert(s(&e.change.decision()["id"]).into()){return Err(Error::Proof);}
        let d=e.change.decision();let date=d["day"].as_i64().ok_or(Error::Proof)?;
        match &e.change{
            Change::Offer{intent}=>{
                let t=&intent.terms;selection(d,t,"offer",None)?;
                if intent.stock.given!=*self.given.get(&t.owner.store).unwrap_or(&0){return Err(Error::Proof);}
                if d["chosen"]=="offer"{
                    if let Some(h)=&t.request{if self.gifts.values().any(|g|g.terms.request.as_ref().is_some_and(|old|old.publication.receipt==h.publication.receipt&&old.listener==h.listener)){return Err(Error::Proof);}}
                    if self.gifts.insert(t.id.clone(),Gift{terms:t.clone(),opening:receipt,closed:None,attempts:BTreeSet::new()}).is_some(){return Err(Error::Proof);}
                }
            },
            Change::Reply{intent,source_before,source_after,after,outcome}=>{
                let g=self.gifts.get(&intent.offer).ok_or(Error::Source)?;let t=&g.terms;selection(d,t,"reply",Some(g.opening))?;
                if intent.opening!=g.opening||g.closed.is_some()||g.attempts.contains(&date)||intent.actor!=t.holder||intent.receiver.members!=t.members||intent.receiver.chunk!=t.owner.chunk
                    ||intent.receiver.account.world!=self.world||intent.receiver.account.household!=t.recipient||intent.receiver.account.name!=t.recipient_name
                    ||intent.receiver.received!=*self.received.get(&t.recipient).unwrap_or(&0)||source_before.given!=*self.given.get(&t.owner.store).unwrap_or(&0)||source_before.population!=t.owner.members.len()as i64{return Err(Error::Proof);}
                source_before.check(date)?;let released=source_before.release(t)?;
                let(q,expected,outcome_expected)=if d["chosen"]=="decline"{(0,source_before.clone(),"declined")}else if let Some(a)=released{(t.quantity,a,"transferred")}else{(0,source_before.clone(),"unavailable")};
                if *source_after!=expected||*after!=intent.receiver.worked(q).map_err(|_|Error::Proof)?||outcome!=outcome_expected{return Err(Error::Proof);}
                if q>0{self.given.insert(t.owner.store.clone(),source_after.given);self.received.insert(t.recipient.clone(),after.received);}
                let g=self.gifts.get_mut(&intent.offer).ok_or(Error::Source)?;g.attempts.insert(date);if outcome!="unavailable"{g.closed=Some(receipt);}
            },
            Change::Revoke{intent}=>{
                let g=self.gifts.get_mut(&intent.offer).ok_or(Error::Source)?;selection(d,&g.terms,"revoke",Some(g.opening))?;
                if g.closed.is_some()||g.opening!=intent.opening||intent.actor!=g.terms.giver{return Err(Error::Proof);}if d["chosen"]=="revoke"{g.closed=Some(receipt);}
            },
        }Ok(())
    }
}
pub(super) fn replay(world:&Value,rows:&[Value])->Result<Book,Error>{
    let _scope=crate::profiling::scope("store_food.replay");crate::profiling::counts(||[("store_food.book_replays",1)]);
    let mut b=Book{world:s(&world["society"]["world"]).into(),gifts:BTreeMap::new(),given:BTreeMap::new(),received:BTreeMap::new(),actions:BTreeSet::new()};
    let index:BTreeMap<_,_>=rows.iter().filter_map(|r|r["id"].as_i64().map(|id|(id,r))).collect();if index.len()!=rows.len(){return Err(Error::History);}let mut first=true;let rule=rules(world)?;
    for row in rows{
        if row["data"].get(MARKER).is_none(){continue;}
        let e=envelope(row)?;let id=row["id"].as_i64().ok_or(Error::Proof)?;let parent=e.source["id"].as_i64().ok_or(Error::Proof)?;
        if !event_declared(row,&world["setting_history"])||ownership::stripped(index.get(&parent).ok_or(Error::Source)?)!=ownership::stripped(&e.source){return Err(Error::Source);}
        if first{let decl:Declaration=serde_json::from_value(world["setting_history"]["food_aid_model"][FIELD].clone()).map_err(|_|Error::Proof)?;
            if decl.first_sequence!=id||row["at"]!=decl.started_day*crate::DAY{return Err(Error::Proof);}first=false;}
        let t=match &e.change{Change::Offer{intent}=>&intent.terms,_=>&b.gifts.get(e.change.key()).ok_or(Error::Source)?.terms};
        let expiry=t.day.checked_add(rule.offer_days).ok_or(Error::Overflow)?.min(t.request.as_ref().map_or(i64::MAX,|h|h.publication.need.expires_day));
        if t.retained_meals!=rule.retained_meals||t.expires!=expiry
            ||t.quantity>i64::try_from(t.members.len()).ok().and_then(|n|n.checked_mul(rule.offered_meals)).ok_or(Error::Overflow)?||row["location"]!=json!(t.owner.chunk)||row["data"]["work"]!=e.change.work(t){return Err(Error::Proof);}
        t.owner.bind(&world["setting_history"],rows,parent)?;
        match &e.change{
            Change::Offer{intent}=>{
                ownership::bind_meal(world,&t.owner.store,&intent.stock.meal,rows)?;
                if let Some(h)=&t.request{
                    super::super::requests::book::check_response_source(&world["setting_history"],&super::super::requests::book::ResponseLink::new(h.clone())).map_err(|_|Error::Source)?;
                    if !super::super::requests::book::known_before(&world["setting_history"],h,parent,t.day,day(world)?).map_err(|_|Error::Source)?{return Err(Error::Source);}
                }
            },
            Change::Reply{source_before,..}=>ownership::bind_meal(world,&t.owner.store,&source_before.meal,rows)?,_=>{},
        }
        b.apply(&e,id)?;
    }
    if first{if let Some(raw)=world["society"]["food_aid"].get(FIELD){let decl:Declaration=serde_json::from_value(raw.clone()).map_err(|_|Error::Proof)?;if decl.automatic.is_none()||decl.first_sequence!=0{return Err(Error::Proof);}}}
    for t in array(&world["regional_graph"]["sites"]){let expected=*b.given.get(s(&t["id"])).unwrap_or(&0);if t.get("store_aid_given_food").is_some()&&world["society"]["food_aid"].get(FIELD).is_none(){return Err(Error::Proof);}if counter(t,"store_aid_given_food")?!=expected{return Err(Error::Proof);}}
    for (id,p)in world["society"]["frontier"]["parties"].as_object().ok_or(Error::Frame)?{let n=*b.received.get(id).unwrap_or(&0);
        if counter(&p["ledger"],"store_aid_received_food")?!=n||counter(&p["ledger"],"received_food")?<n{return Err(Error::Proof);}}
    if b.given.keys().any(|id|ownership::site(world,id).is_err())||b.received.keys().any(|id|world["society"]["frontier"]["parties"].get(id).is_none()){return Err(Error::Source);}Ok(b)
}
