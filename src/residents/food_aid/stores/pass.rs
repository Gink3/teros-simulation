//! Two exclusive entered passes around the ordinary frontier day. Replays occur
//! at pass boundaries, never once per resident or private-stock candidate.
use super::*;
use super::super::requests::{book::Book as Requests,communication::HeardNeed};
fn requests(world:&Value,d:i64)->Result<Requests,Error>{
    let b:Requests=serde_json::from_value(world["society"]["food_requests"].clone()).map_err(|_|Error::Proof)?;
    b.public_needs(world,d).map_err(|_|Error::Proof)?;Ok(b)
}
pub(super) fn response_in(world:&Value,store:&str,giver:&str,h:&HeardNeed,r:&Read,b:&Requests)->Result<OfferIntent,Error>{
    if !policy::enabled(world){return Err(Error::Disabled);}
    let d=action_day(world,true)?;
    if !b.unanswered(s(&world["society"]["world"]),giver,d).map_err(|_|Error::Proof)?.contains(h){return Err(Error::Unavailable);}
    if r.book.gifts.values().any(|g|g.terms.request.as_ref().is_some_and(|old|old.publication.receipt==h.publication.receipt&&old.listener==giver)){return Err(Error::Closed);}
    let mut p=offer_in(world,store,giver,&h.publication.need.author,r)?;
    p.terms.request=Some(h.clone());p.terms.quantity=p.terms.quantity.min(h.publication.need.quantity);
    p.terms.expires=p.terms.expires.min(h.publication.need.expires_day);p.terms.id=p.terms.identity();p.terms.check()?;
    p.decision=choose(world,&p.terms,&p.terms.giver,"offer",None)?;
    if r.book.gifts.contains_key(&p.terms.id)||r.book.actions.contains(s(&p.decision["id"])){return Err(Error::Closed);}Ok(p)
}
pub(super) fn prepare_response(world:&Value,store:&str,giver:&str,h:&HeardNeed,r:&Read)->Result<OfferIntent,Error>{response_in(world,store,giver,h,r,&requests(world,day(world)?)?)}
pub(super) fn advance(world:&mut Value,d:i64)->Result<(),Error>{
    let _scope=crate::profiling::scope("store_food.response_pass");
    if action_day(world,true)?!=d{return Err(Error::Frame);}let mut r=read(world)?;let requests=requests(world,d)?;
    crate::profiling::counts(||[("store_food.response_pass.begins",1)]);
    let gifts:Vec<_>=r.book.gifts.values().filter(|g|g.closed.is_none()&&g.terms.request.is_some()).map(|g|(g.terms.id.clone(),g.terms.holder.id.clone())).collect();
    for(id,holder)in gifts{
        match reply_in(world,&id,&holder,&r){
            Ok(p)=>{let t=&gift(&r,&id,d)?.terms;let before=match Stock::observe(world,t,d,&r.rows){Ok(v)=>v,Err(e)if is_refusal(&e)=>continue,Err(e)=>return Err(e)};let release=before.release(t)?;
                let(outcome,source_after,q)=if p.decision["chosen"]=="decline"{("declined",before.clone(),0)}else if let Some(a)=release{("transferred",a,t.quantity)}else{("unavailable",before.clone(),0)};
                let after=p.receiver.worked(q)?;write(world,&mut r,journal::Change::Reply{intent:p,source_before:before,source_after,after,outcome:outcome.into()})?;
            },Err(e)if is_refusal(&e)=>{},Err(e)=>return Err(e),
        }
    }
    // Iterate only actual hearers, not all people or all towns. Eligibility and
    // ownership are current physical facts; no private recipient need is read.
    for giver in requests.listeners(){
        let person=&world["society"]["people"][&giver];let store=s(&person["location"]).to_owned();
        if person["alive"]!=true||!array(&world["regional_graph"]["sites"]).iter().any(|t|t["id"]==store){continue;}
        for h in requests.unanswered(s(&world["society"]["world"]),&giver,d).map_err(|_|Error::Proof)?{
            match response_in(world,&store,&giver,&h,&r,&requests){
                Ok(p)=>{write(world,&mut r,journal::Change::Offer{intent:p})?;break;},
                Err(e)if is_refusal(&e)=>{},Err(e)=>return Err(e),
            }
        }
    }
    // Reconstruct independently at the end of the uninterrupted world borrow.
    let expected=r.book;let actual=read(world)?.book;if expected!=actual{return Err(Error::Proof);}Ok(())
}
