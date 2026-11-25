use super::*;
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Owner{
    pub world:String,pub store:String,pub store_name:String,pub household:String,pub household_name:String,
    pub chunk:[i64;2],pub members:Vec<Member>,founding:Value,choice:Value,
    #[serde(default,skip_serializing_if="Option::is_none")]municipality:Option<crate::government::food_authority::Authority>,
}
pub(super) fn stripped(row:&Value)->Value{let mut r=row.clone();if let Some(m)=r["data"].as_object_mut(){m.remove("archive_evidence");}canonical(&r)}
pub(super) fn site<'a>(world:&'a Value,id:&str)->Result<&'a Value,Error>{
    let mut rows=array(&world["regional_graph"]["sites"]).iter().filter(|r|r["id"]==id);let r=rows.next().ok_or(Error::Unavailable)?;
    if rows.next().is_some(){return Err(Error::Proof);}Ok(r)
}
pub(super) fn named(state:&Value,id:&str)->Result<Member,Error>{
    let p=&state["people"][id];if p["id"]!=id||s(&p["name"]).is_empty()||p["alive"]!=true{return Err(Error::Unavailable);}
    Ok(Member{id:id.into(),name:s(&p["name"]).into(),born_day:p["born_day"].as_i64().ok_or(Error::Proof)?})
}
fn at_store(world:&Value,store:&str,household:&str)->Result<Vec<Member>,Error>{
    let state=&world["society"];let p=&state["frontier"]["parties"][household];
    if p["id"]!=household||p["status"]!="established"||p["settlement_id"]!=store||s(&p["name"]).is_empty(){return Err(Error::Unavailable);}
    let mut members=Vec::new();for(id,person)in state["people"].as_object().ok_or(Error::Frame)?{
        if person["alive"]!=true{continue;}
        if crate::government::home(state,&world["regional_graph"],person)==store{
            // This first private-store contract does not assign shared or
            // visiting families' property to a founding coordinator.
            if person["household_id"]!=household||person["location"]!=store{return Err(Error::Unavailable);}
            if !array(&p["household_members"]).iter().any(|m|m==id){return Err(Error::Proof);}members.push(named(state,id)?);
        }
    }members.sort_by(|a,b|a.id.cmp(&b.id));if members.is_empty(){return Err(Error::Unavailable);}Ok(members)
}
impl Owner{
    pub(super) fn capture(world:&Value,store:&str,rows:&[Value])->Result<Self,Error>{
        Self::capture_in(world,store,rows,None)
    }
    /// Private title remains private under a municipality whose actual charter
    /// preserves household ownership. This permits voluntary public funding,
    /// never municipal appropriation or authority over shared foundations.
    pub(crate) fn for_contribution(world:&Value,store:&str,rows:&[Value],authority:&crate::government::food_authority::Authority)->Result<Self,Error>{
        authority.recheck(world).map_err(|_|Error::Unavailable)?;Self::capture_in(world,store,rows,Some(authority.clone()))
    }
    fn capture_in(world:&Value,store:&str,rows:&[Value],municipality:Option<crate::government::food_authority::Authority>)->Result<Self,Error>{
        let t=site(world,store)?;let state=&world["society"];
        if t["kind"]!="settlement"||["abandoned","ruined"].contains(&s(&t["status"]))||s(&t["name"]).is_empty()||t.get("founding_charter").is_some()||!array(&t["founder_households"]).is_empty(){return Err(Error::Unavailable);}
        if let Some(a)=&municipality{if a.settlement!=store||t["controller"]!=a.polity{return Err(Error::Unavailable);}}
        else if !s(&t["controller"]).is_empty(){return Err(Error::Unavailable);}
        let mut found=rows.iter().filter(|r|r["domain"]=="frontier"&&r["kind"]=="settlement_founded"&&r["data"]["effects"]["site_id"]==store);
        let actual=found.next().ok_or(Error::Unavailable)?;if found.next().is_some(){return Err(Error::Proof);}
        let inferred=s(&actual["subject"]);let household=if t.get("owner_household").is_some(){s(&t["owner_household"])}else if municipality.is_some(){inferred}else{""};
        if household.is_empty()||household!=inferred{return Err(Error::Unavailable);}
        let members=at_store(world,store,household)?;if t["population"]!=json!(members.len()){return Err(Error::Unavailable);}
        let action=s(&actual["cause"]).strip_prefix("decision/").ok_or(Error::Proof)?;
        let choice=original_choice(rows,actual,action)?;
        let owner=Self{world:s(&state["world"]).into(),store:store.into(),store_name:s(&t["name"]).into(),household:household.into(),
            household_name:s(&state["frontier"]["parties"][household]["name"]).into(),chunk:serde_json::from_value(t["chunk"].clone()).map_err(|_|Error::Proof)?,members,founding:stripped(actual),choice,municipality};
        owner.check()?;if owner.founding["data"]["effects"]["founder_ids"]!=t["founder_ids"]{return Err(Error::Proof);}Ok(owner)
    }
    pub(crate) fn municipality(&self)->Option<&crate::government::food_authority::Authority>{self.municipality.as_ref()}
    pub(crate) fn check(&self)->Result<(),Error>{
        if let Some(a)=&self.municipality{if a.world!=self.world||a.settlement!=self.store||a.constitution["economy"]["ownership"]!="private_household"{return Err(Error::Proof);}}
        let r=&self.founding;let d=&self.choice;let at=r["at"].as_i64().ok_or(Error::Proof)?;let id=r["id"].as_i64().ok_or(Error::Proof)?;
        if self.world.is_empty()||self.store.is_empty()||self.store_name.is_empty()||self.household.is_empty()||self.household_name.is_empty()||self.chunk.iter().any(|n|*n<0)
            ||self.members.is_empty()||!self.members.windows(2).all(|m|m[0].id<m[1].id)||self.members.iter().any(|m|m.id.is_empty()||m.name.is_empty())
            ||!crate::history::valid_event(r,at,id)||r["domain"]!="frontier"||r["kind"]!="settlement_founded"||r["subject"]!=self.household||r["location"]!=json!(self.chunk)
            ||r["data"]["effects"]["site_id"]!=self.store||r["data"]["effects"]["outcome"]!="settlement_founded"
            ||r["cause"]!=format!("decision/{}",s(&d["id"]))||r["data"]["action_id"]!=d["id"]
            ||d["action"]!="build"||d["chosen"]!="build"||d["accepted"]!=true||d["group_id"]!=self.household
            ||d["day"].as_i64().and_then(|n|n.checked_mul(crate::DAY))!=Some(at)||!crate::chronicle::decision_proof(d,at)
            ||r["data"]["attribution"]["actor_id"]!=d["actor_id"]||r["data"]["attribution"]["actor_name"]!=d["actor_name"]
            ||!array(&r["data"]["effects"]["founder_ids"]).iter().any(|v|*v==d["actor_id"]){return Err(Error::Proof);}Ok(())
    }
    pub(crate) fn bind(&self,history:&Value,rows:&[Value],before:i64)->Result<(),Error>{
        self.check()?;let id=self.founding["id"].as_i64().ok_or(Error::Proof)?;if id>=before{return Err(Error::Source);}
        if let Some(a)=&self.municipality{if a.world!=self.world||a.settlement!=self.store{return Err(Error::Source);}a.check_history(history,rows,before).map_err(|_|Error::Source)?;}
        if rows.iter().any(|r|r["id"].as_i64().is_some_and(|n|n>id&&n<before)&&((r["domain"]=="control"&&r["subject"]==self.store)
            ||(r["domain"]=="government"&&r["kind"]=="charter_enacted"&&r["data"]["polity"]["seat"]==self.store&&self.municipality.as_ref().map_or(true,|a|r["data"]["polity"]["id"]!=a.polity)))){return Err(Error::Source);}
        let mut actual=rows.iter().filter(|r|r["id"]==id);let row=actual.next().ok_or(Error::Source)?;
        if actual.next().is_some()||stripped(row)!=self.founding||original_choice(rows,row,s(&self.choice["id"]))?!=self.choice{return Err(Error::Source);}Ok(())
    }
    pub(crate) fn recheck(&self,world:&Value,rows:&[Value])->Result<(),Error>{
        if let Some(a)=&self.municipality{a.recheck(world).map_err(|_|Error::Unavailable)?;}
        if Self::capture_in(world,&self.store,rows,self.municipality.clone())?!=*self{return Err(Error::Stale);}Ok(())
    }
}
fn original_choice(rows:&[Value],row:&Value,action:&str)->Result<Value,Error>{
    let embedded=row["data"]["archive_evidence"]["decisions"].get(action);let mut originals=rows.iter().filter(|r|r["domain"]=="decision"&&r["data"]["action_id"]==action);
    let original=originals.next();if originals.next().is_some(){return Err(Error::Source);}
    let d=original.map(|r|&r["data"]["decision"]).or(embedded).ok_or(Error::Source)?;
    if embedded.is_some_and(|v|canonical(v)!=canonical(d))||original.is_some_and(|r|r["id"].as_i64().zip(row["id"].as_i64()).map_or(true,|(a,b)|a>=b))
        ||d["id"]!=action||!crate::chronicle::decision_proof(d,row["at"].as_i64().ok_or(Error::Source)?){return Err(Error::Source);}Ok(canonical(d))
}
/// Own residents' actual daily meal, retained in the current window or its
/// archived monthly balance. A quantity in incoming cargo is never stock here.
pub(crate) fn meal(world:&Value,store:&str,day:i64,population:i64,rows:&[Value])->Result<Value,Error>{
    let t=site(world,store)?;let mut found=None;
    for r in array(&t["food_action_window"]).iter().chain(rows.iter().filter(|r|r["domain"]=="settlement"&&r["kind"]=="food_balance"&&r["subject"]==store).flat_map(|r|array(&r["data"]["action_receipts"]))) {
        if r["day"]==day&&r["action"]=="settlement_food_day"{
            if r["population"]!=population||r["food_consumed"]!=population{return Err(Error::Unavailable);}
            if found.as_ref().is_some_and(|old|old!=r){return Err(Error::Proof);}found=Some(r.clone());
        }
    }found.ok_or(Error::Unavailable)
}
pub(crate) fn bind_meal(world:&Value,store:&str,row:&Value,rows:&[Value])->Result<(),Error>{
    let day=row["day"].as_i64().ok_or(Error::Proof)?;let pop=row["population"].as_i64().filter(|n|*n>0).ok_or(Error::Proof)?;
    if meal(world,store,day,pop,rows).map_err(|_|Error::Source)?!=*row{return Err(Error::Source);}Ok(())
}
