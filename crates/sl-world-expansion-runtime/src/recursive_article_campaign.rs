//! Depth-bounded candidate article acquisition. Source depth is not graph-hop depth.
//! Reuses Wikimedia exact revision provider and proof-search gap routes. No identity,
//! semantic payment, proof closure, or completeness follows from acquisition.
use std::collections::{BTreeMap,BTreeSet};
use serde_json::{json,Value};
use sensiblaw_proof_search_loop::frontier::{ProofFrontier,ResidualStatus};
use sensiblaw_proof_search_loop::gap_world_routes::{GapWorldGraph,Node,NodeKind};
use sensiblaw_wikimedia_candidate_provider::{fetch_selected_article_revision,fetch_revision_links,
    parse_exact_article_revision,parse_revision_links};

#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord, serde::Serialize, serde::Deserialize)]
pub struct ArticleKey { pub site:String,pub page:u64,pub revision:u64 }
impl ArticleKey {
    fn from_receipt(v:&Value)->Result<Self,String>{
        Ok(Self{site:v["site"].as_str().ok_or("missing site")?.into(),
            page:v["page_id"].as_u64().filter(|n|*n>0).ok_or("invalid page")?,
            revision:v["revision_id"].as_u64().filter(|n|*n>0).ok_or("invalid revision")?})
    }
}
#[derive(Clone,Debug,PartialEq,Eq, serde::Serialize, serde::Deserialize)]
pub struct ArticlePacket {
    pub receipt:Value,pub discovery:Vec<u8>,pub original_response:Vec<u8>,
    pub wikitext:String,pub links:Value,pub link_response:Vec<u8>,
}
impl ArticlePacket{
    pub fn reopen(&self,route:&str)->Result<ArticleKey,String>{
        let key=ArticleKey::from_receipt(&self.receipt)?;
        let (original,text)=parse_exact_article_revision(route,key.page,key.revision,&self.original_response)
            .map_err(|e|e.to_string())?;
        if self.wikitext!=text||original.as_object().ok_or("invalid receipt")?.iter()
            .any(|(k,v)|self.receipt.get(k)!=Some(v)){return Err("original receipt mismatch".into());}
        let links=parse_revision_links(&original,&self.link_response).map_err(|e|e.to_string())?;
        if self.links!=links{return Err("link receipt mismatch".into());}
        Ok(key)
    }
}
/// Explicit caller permission is necessary; no auto-execution from a gap.
pub struct NativeArticleProvider { pub acquisition_authorized:bool }
impl NativeArticleProvider{
    pub fn acquire(&self,route:&str)->Result<ArticlePacket,String>{
        if !self.acquisition_authorized{return Err("acquisition not authorized".into());}
        let (receipt,discovery,original_response,wikitext)=
            fetch_selected_article_revision(route).map_err(|e|e.to_string())?;
        let (links,link_response)=fetch_revision_links(&receipt,&original_response).map_err(|e|e.to_string())?;
        Ok(ArticlePacket{receipt,discovery,original_response,wikitext,links,link_response})
    }
}
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord, serde::Serialize, serde::Deserialize)]
pub struct Origin{
    pub parent:Option<ArticleKey>,
    pub depth:usize,
    /// Exact original link row ordinal or a native mention/identity demand coordinate.
    pub witness_ref:String,
}
#[derive(Clone,Debug,PartialEq,Eq, serde::Serialize, serde::Deserialize)]
pub enum Outcome{Acquired(ArticleKey),Failed(String)}
#[derive(Clone,Debug,Default)]
pub struct Campaign{
    pub origins:BTreeMap<String,BTreeSet<Origin>>,
    pub outcomes:BTreeMap<String,Outcome>,
    pub packets:BTreeMap<ArticleKey,ArticlePacket>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq, serde::Serialize, serde::Deserialize)]
pub struct Bounds{pub article_depth:usize,pub max_attempts:usize,pub graph_hops:usize}
#[derive(Clone,Debug,PartialEq,Eq, serde::Serialize, serde::Deserialize)]
pub struct Selection{pub route:String,pub depth:usize,pub gap_refs:Vec<String>,
    #[serde(default)] pub gap_witnesses:Vec<Value>}
impl Campaign{
    pub fn seed(&mut self,route:String){
        self.origins.entry(route).or_default().insert(Origin{parent:None,depth:0,witness_ref:"campaign:seed".into()});
    }
    fn route_depth(&self,route:&str)->Option<usize>{
        self.origins.get(route)?.iter().map(|o|o.depth).min()
    }
    fn key_depth(&self,key:&ArticleKey)->Option<usize>{
        self.outcomes.iter().filter_map(|(route,outcome)|
            if outcome==&Outcome::Acquired(key.clone()){self.route_depth(route)}else{None}).min()
    }
    /// Additional native mention targets must have an actual acquired parent and
    /// a source-local witness. A nomination is not identity or page existence.
    pub fn nominate(&mut self,parent:&ArticleKey,route:String,witness_ref:String)->Result<(),String>{
        self.nominate_many(parent,[(route,witness_ref)])
    }
    /// Shared parent coordinate: compute the parent depth once for an entire
    /// original article's mention/link inventory. Every witness survives.
    pub fn nominate_many(&mut self,parent:&ArticleKey,rows:impl IntoIterator<Item=(String,String)>)->Result<(),String>{
        if !self.packets.contains_key(parent){return Err("missing source-local nomination parent".into());}
        let depth=self.key_depth(parent).ok_or("unbound parent")?.checked_add(1).ok_or("depth overflow")?;
        let mut shorter=false;
        for (route,witness_ref) in rows{
            if route.trim().is_empty()||witness_ref.trim().is_empty(){return Err("missing source-local nomination witness".into());}
            if self.outcomes.contains_key(&route)&&self.route_depth(&route).is_some_and(|old|depth<old){shorter=true;}
            self.origins.entry(route).or_default().insert(Origin{parent:Some(parent.clone()),depth,witness_ref});
        }
        if shorter{self.normalize_depths()?;}
        Ok(())
    }

    /// Shortest article-depth closure over acquired immutable revisions and
    /// their original nomination edges. This is separate from graph hops;
    /// an alias/new seed cannot leave descendants incorrectly outside k.
    pub fn normalize_depths(&mut self)->Result<(),String>{
        use std::collections::VecDeque;
        let mut children=BTreeMap::<ArticleKey,BTreeSet<String>>::new();
        let mut depths=BTreeMap::<String,usize>::new();
        let mut queue=VecDeque::new();
        for (route,origins) in &self.origins{
            if origins.is_empty(){return Err("empty original lineage".into());}
            for origin in origins{
                if let Some(parent)=&origin.parent{
                    if !self.packets.contains_key(parent){return Err("foreign lineage parent".into());}
                    children.entry(parent.clone()).or_default().insert(route.clone());
                }else if depths.insert(route.clone(),0).is_none(){queue.push_back(route.clone());}
            }
        }
        let mut key_depths=BTreeMap::<ArticleKey,usize>::new();
        while let Some(route)=queue.pop_front(){
            let depth=depths[&route];
            let Some(Outcome::Acquired(key))=self.outcomes.get(&route) else{continue;};
            if key_depths.get(key).is_some_and(|old|*old<=depth){continue;}
            key_depths.insert(key.clone(),depth);
            let next=depth.checked_add(1).ok_or("depth overflow")?;
            if let Some(targets)=children.get(key){
                for target in targets{
                    if depths.get(target).map_or(true,|old|next<*old){
                        depths.insert(target.clone(),next);queue.push_back(target.clone());
                    }
                }
            }
        }
        if depths.len()!=self.origins.len(){return Err("unreachable original lineage".into());}
        for origins in self.origins.values_mut(){
            let mut revised=BTreeSet::new();
            for mut origin in std::mem::take(origins){
                origin.depth=match &origin.parent{None=>0,Some(k)=>key_depths.get(k).ok_or("unreachable parent")?
                    .checked_add(1).ok_or("depth overflow")?};
                revised.insert(origin);
            }
            *origins=revised;
        }
        Ok(())
    }
    /// BFS depth remains primary, proof-gap count orders within depth. Retains
    /// every origin and every gap; no gap is required for ordinary breadth.
    pub fn select(&self,bounds:Bounds,frontier:&ProofFrontier,graph:&GapWorldGraph)
        ->Result<Option<Selection>,String>{
        if self.outcomes.len()>=bounds.max_attempts{return Ok(None);}
        let read=self.outcomes.iter().filter_map(|(r,o)|if matches!(o,Outcome::Acquired(_)){
            Some(Node{kind:NodeKind::Article,reference:r.clone()})}else{None}).collect();
        let candidates=self.origins.keys().filter(|route|!self.outcomes.contains_key(*route))
            .map(|route|Ok((route.clone(),self.route_depth(route).ok_or("empty lineage")?)))
            .collect::<Result<Vec<_>,String>>()?.into_iter().filter(|(_,d)|*d<=bounds.article_depth);
        Self::rank_candidates(bounds,frontier,graph,&read,candidates)
    }
    /// Same original rank/verify rule for a complete minimum-depth indexed
    /// workset. All candidate routes must be unattempted; bounded graph
    /// completeness is the caller's explicit receiver obligation.
    pub fn rank_candidates(bounds:Bounds,frontier:&ProofFrontier,graph:&GapWorldGraph,
        read:&BTreeSet<Node>,candidates:impl IntoIterator<Item=(String,usize)>)->Result<Option<Selection>,String>{
        let plan=graph.plan_selection(&[],&frontier.residuals,read,bounds.graph_hops).map_err(|e|format!("{e:?}"))?;
        let indexed=plan.targets.iter().map(|t|(&t.target,t)).collect::<BTreeMap<_,_>>();
        let mut ranked=Vec::new();
        for (route,depth) in candidates{
            if depth>bounds.article_depth{return Err("foreign candidate depth".into());}
            let target=Node{kind:NodeKind::Article,reference:route.clone()};
            let mut gaps=BTreeSet::new();let mut witnesses=Vec::new();
            if let Some(t)=indexed.get(&target){
                for g in &t.gaps{
                    if frontier.residuals.iter().any(|r|graph.verify_gap_route(g,r,&target,bounds.graph_hops)){
                        gaps.insert(g.residual_ref.clone());
                        witnesses.push(json!({"residual_ref":g.residual_ref,"proposition_ref":g.proposition_ref,
                            "producer_class_ref":g.producer_class_ref,"jurisdiction_ref":g.jurisdiction_ref,
                            "authority_requirement_ref":g.authority_requirement_ref,
                            "nodes":g.route.nodes,"observation_refs":g.route.observation_refs,
                            "candidate_only":true,"proof_payment_created":false}));
                    }
                }
            }
            ranked.push(Selection{route:route.clone(),depth,gap_refs:gaps.into_iter().collect(),gap_witnesses:witnesses});
        }
        ranked.sort_by(|a,b|a.depth.cmp(&b.depth).then_with(||b.gap_refs.len().cmp(&a.gap_refs.len()))
            .then_with(||a.route.cmp(&b.route)));
        Ok(ranked.into_iter().next())
    }
    /// Expand already-reopened provider inventory. Boundary rows remain in the
    /// packet; candidates outside k remain visible but are not acquired.
    fn expand_links(&mut self,key:&ArticleKey)->Result<(),String>{
        let rows=self.packets.get(key).ok_or("missing packet")?.links["rows"]
            .as_array().ok_or("missing link inventory")?.clone();
        let mut nominations=Vec::new();
        for row in rows{
            if let Some(route)=row["candidate_route"].as_str(){
                let ordinal=row["ordinal"].as_u64().ok_or("missing link ordinal")?;
                nominations.push((route.into(),format!("mediawiki:{}:{}:{}:link:{ordinal}",key.site,key.page,key.revision)));
            }
        }
        self.nominate_many(key,nominations)
    }
    /// Stages a single acquisition; caller persists the staged checkpoint and
    /// raw packet before replacing live state. Failure remains a visible outcome.
    pub fn stage(&self,bounds:Bounds,selection:&Selection,result:Result<ArticlePacket,String>)
        ->Result<Self,String>{
        if self.outcomes.len()>=bounds.max_attempts||self.outcomes.contains_key(&selection.route)||
           self.route_depth(&selection.route)!=Some(selection.depth)||selection.depth>bounds.article_depth{
            return Err("stale or out-of-budget selection".into());
        }
        let mut staged=self.clone();
        match result{
            Err(reason)=>{staged.outcomes.insert(selection.route.clone(),Outcome::Failed(reason));}
            Ok(packet)=>{
                let key=packet.reopen(&selection.route)?;
                // Alias routes share the immutable article identity; preserve
                // each route outcome. Exact original text must agree.
                let known_revision=staged.packets.contains_key(&key);
                if let Some(old)=staged.packets.get(&key){
                    if old.wikitext!=packet.wikitext{return Err("conflicting exact revision".into());}
                    // Rendered link manifests may vary with template state.
                    // Do not silently replace the retained original manifest.
                    if old.links["rows"]!=packet.links["rows"]{
                        return Err("same revision, different link manifestation; retain separately".into());
                    }
                }else{staged.packets.insert(key.clone(),packet);}
                staged.outcomes.insert(selection.route.clone(),Outcome::Acquired(key.clone()));
                staged.expand_links(&key)?;
                if known_revision{staged.normalize_depths()?;}
            }
        }
        Ok(staged)
    }
    pub fn report(&self,bounds:Bounds,frontier:&ProofFrontier)->Value{
        let eligible=self.origins.keys().filter(|r|self.route_depth(r).is_some_and(|d|d<=bounds.article_depth)).count();
        let pending=self.origins.keys().filter(|r|!self.outcomes.contains_key(*r)&&self.route_depth(r).is_some_and(|d|d<=bounds.article_depth)).count();
        json!({"schema":"slr.recursive-article-campaign-progress.v1","max_depth":bounds.article_depth,
            "attempt_budget":bounds.max_attempts,"discovered_routes":self.origins.len(),"eligible_routes":eligible,
            "attempted_routes":self.outcomes.len(),"unique_original_revisions":self.packets.len(),
            "failed_routes":self.outcomes.values().filter(|o|matches!(o,Outcome::Failed(_))).count(),
            "pending_in_depth":pending,"breadth_exhausted":pending==0,
            "open_residual_refs":frontier.residuals.iter().filter(|r|r.status==ResidualStatus::Open).map(|r|&r.residual_ref).collect::<Vec<_>>(),
            "candidate_only":true,"world_truth_paid":false,"proof_closure_paid":false,
            "all_page_bearing_targets_paid":false})
    }
}
/// Caller-supplied native ingestion / golden consumer re-entry. Must use
/// established SLR source, proof and PG owners. The campaign does not invent
/// payments or revise consumer identity. The sink must commit checkpoint and
/// re-entry together, or leave the live state unchanged.
pub fn step<A,R,S>(campaign:&mut Campaign,frontier:&mut ProofFrontier,graph:&mut GapWorldGraph,
    bounds:Bounds,mut acquire:A,mut reenter:R,mut persist:S)->Result<bool,String>
where A:FnMut(&str)->Result<ArticlePacket,String>,
      R:FnMut(&mut Campaign,&Selection,&ProofFrontier,&GapWorldGraph)->Result<(ProofFrontier,GapWorldGraph),String>,
      S:FnMut(&Campaign,&ProofFrontier,&GapWorldGraph)->Result<(),String>{
    let Some(selection)=campaign.select(bounds,frontier,graph)? else{return Ok(false);};
    let mut staged=campaign.stage(bounds,&selection,acquire(&selection.route))?;
    let (next,new_graph)=reenter(&mut staged,&selection,frontier,graph)?;
    if next.consumer_ref!=frontier.consumer_ref{return Err("producer rewrote consumer".into());}
    persist(&staged,&next,&new_graph)?;
    *campaign=staged;*frontier=next;*graph=new_graph;
    Ok(true)
}

#[cfg(test)]
mod tests{
    use super::*;
    fn frontier()->ProofFrontier{ProofFrontier{consumer_ref:"consumer:test".into(),frontier_ref:"f".into(),
        residuals:vec![],satisfied_payment_refs:vec![],contested_coordinate_refs:vec![],authority_blocked_refs:vec![],
        authority:"experimental_candidate_only"}}
    fn packet(route:&str,page:u64,revision:u64,titles:&[&str])->ArticlePacket{
        let original_response=serde_json::to_vec(&json!({"query":{"pages":[{"ns":0,"pageid":page,"title":"Fixture",
            "revisions":[{"revid":revision,"timestamp":"2020-01-01T00:00:00Z","slots":{"main":{"contentmodel":"wikitext","content":"fixture"}}}]}]}})).unwrap();
        let (receipt,wikitext)=parse_exact_article_revision(route,page,revision,&original_response).unwrap();
        let rows:Vec<_>=titles.iter().map(|title|json!({"ns":0,"title":title,"exists":true})).collect();
        let link_response=serde_json::to_vec(&json!({"parse":{"pageid":page,"revid":revision,"links":rows}})).unwrap();
        let links=parse_revision_links(&receipt,&link_response).unwrap();
        ArticlePacket{receipt,discovery:vec![],original_response,wikitext,links,link_response}
    }
    fn url(t:&str)->String{format!("https://en.wikipedia.org/wiki/{t}")}
    #[test]
    fn depth_one_breadth_survives_empty_proof_frontier_and_keeps_depth_two(){
        let graph=GapWorldGraph::from_associations([]).unwrap();
        let f=frontier();let b=Bounds{article_depth:1,max_attempts:10,graph_hops:5};
        let mut c=Campaign::default();c.seed(url("Bush"));
        let a=c.select(b,&f,&graph).unwrap().unwrap();
        c=c.stage(b,&a,Ok(packet(&a.route,1,11,&["Rice","Powell"]))).unwrap();
        let a=c.select(b,&f,&graph).unwrap().unwrap();
        assert_eq!(a.depth,1);
        c=c.stage(b,&a,Ok(packet(&a.route,2,22,&["Other"]))).unwrap();
        let a=c.select(b,&f,&graph).unwrap().unwrap();
        c=c.stage(b,&a,Ok(packet(&a.route,3,33,&["Other"]))).unwrap();
        assert!(c.select(b,&f,&graph).unwrap().is_none());
        assert_eq!(c.origins[&url("Other")].len(),2);
        assert_eq!(c.route_depth(&url("Other")),Some(2));
        assert_eq!(c.report(b,&f)["breadth_exhausted"],true);
        assert_eq!(c.report(b,&f)["all_page_bearing_targets_paid"],false);
    }
    #[test]
    fn shorter_alias_propagates_to_previously_nominated_descendants(){
        let graph=GapWorldGraph::from_associations([]).unwrap();let f=frontier();
        let b=Bounds{article_depth:5,max_attempts:10,graph_hops:5};
        let mut c=Campaign::default();c.seed(url("Root"));
        let sel=c.select(b,&f,&graph).unwrap().unwrap();
        c=c.stage(b,&sel,Ok(packet(&sel.route,1,11,&["Middle"]))).unwrap();
        let sel=c.select(b,&f,&graph).unwrap().unwrap();
        c=c.stage(b,&sel,Ok(packet(&sel.route,2,22,&["Leaf"]))).unwrap();
        let sel=c.select(b,&f,&graph).unwrap().unwrap();
        c=c.stage(b,&sel,Ok(packet(&sel.route,3,33,&["Child"]))).unwrap();
        assert_eq!(c.route_depth(&url("Child")),Some(3));
        c.seed(url("Leaf"));c.normalize_depths().unwrap();
        assert_eq!(c.route_depth(&url("Child")),Some(1));
        assert_eq!(c.origins[&url("Child")].len(),1);
    }
    #[test]
    fn persistence_failure_does_not_advance_live_campaign(){
        let mut c=Campaign::default();c.seed(url("Bush"));
        let mut f=frontier();let mut g=GapWorldGraph::from_associations([]).unwrap();
        let result=step(&mut c,&mut f,&mut g,Bounds{article_depth:1,max_attempts:2,graph_hops:2},
            |route|Ok(packet(route,1,11,&[])),|_,_,f,g|Ok((f.clone(),g.clone())),|_,_,_|Err("disk".into()));
        assert!(result.is_err());assert!(c.outcomes.is_empty());
    }
}


/// Result of the existing indexed source-route selection. Exhausted is not
/// proof closure; held is not source absence. The caller owns I/O and consent.
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum IndexedArticlePlan {
    Held,
    Exhausted,
    Selected { receipt:Value, sequence:i64, head_ref:String },
}

fn required_route_field<'a>(value:&'a Value,key:&str)->Result<&'a str,Box<dyn std::error::Error>>{
    value[key].as_str().filter(|s|!s.is_empty())
        .ok_or_else(||format!("missing {key}").into())
}

/// Provider-specific article chart over the existing generic gap-route and PG
/// owners. Consumer, campaign and live residuals are caller data, not a named
/// case or corpus. No filesystem, argument parsing, network or payment here.
/// Scope completeness remains unpaid; the existing reservation checks the
/// predecessor and route epoch before executing any provider call.
pub fn select_indexed_article_route(
    db:&sensiblaw_pg_source_store::DatabaseConfig,consumer:&str,campaign:&str,
    residuals:Vec<sensiblaw_proof_search_loop::frontier::ProofResidual>,
)->Result<IndexedArticlePlan,Box<dyn std::error::Error>>{
    use sensiblaw_pg_source_store::{read_native_candidate_route_workset,
        read_native_candidate_campaign_neighbourhood,read_native_candidate_route_origins,
        read_native_candidate_adopted_residuals,inspect_consumer_formal_route_demands};
    use sensiblaw_proof_search_loop::frontier::ProofResidual;
    use sensiblaw_proof_search_loop::gap_world_routes::{Association,bind_original_event_dependencies};
    if residuals.iter().any(|r|r.status!=sensiblaw_proof_search_loop::frontier::ResidualStatus::Open){
        return Err("only original open residual inputs admitted".into());}
    let mut frontier=ProofFrontier{consumer_ref:consumer.into(),frontier_ref:"recursive:recorded-frontier".into(),
        residuals,satisfied_payment_refs:vec![],contested_coordinate_refs:vec![],authority_blocked_refs:vec![],
        authority:"experimental_candidate_only"};
    let mut archived:Vec<ProofResidual>=read_native_candidate_adopted_residuals((db,consumer,campaign))?
        .into_iter().map(serde_json::from_value).collect::<Result<_,_>>()?;
    archived.sort_by(|a,b|a.residual_ref.cmp(&b.residual_ref));
    frontier.residuals.sort_by(|a,b|a.residual_ref.cmp(&b.residual_ref));
    if archived!=frontier.residuals{return Err("original residual inventory changed; native registered frontier update not yet admitted".into());}
    let w=read_native_candidate_route_workset((db,consumer,campaign),10000)?;
    if w["unfinished_acquisition"]==true{return Ok(IndexedArticlePlan::Held);}
    if w["truncated"]==true{return Err("minimum-depth workset truncated; selection held".into());}
    let bounds:Bounds=serde_json::from_value(w["bounds"].clone())?;
    let candidates=w["routes"].as_array().ok_or("invalid native workset")?.iter().map(|r|
        Ok((required_route_field(r,"route")?.to_owned(),usize::try_from(r["depth"].as_u64().ok_or("invalid depth")?)?)))
        .collect::<Result<Vec<_>,Box<dyn std::error::Error>>>()?;
    if candidates.is_empty(){return Ok(IndexedArticlePlan::Exhausted);}
    let seq=w["sequence"].as_i64().ok_or("missing checkpoint sequence")?;
    let epoch=w["route_epoch"].as_i64().ok_or("missing route epoch")?;
    let head=required_route_field(&w,"head_ref")?;
    let seeds=candidates.iter().map(|(r,_)|Node{kind:NodeKind::Article,reference:r.clone()}.coordinate()).collect::<Vec<_>>();
    // For each candidate target, every <=h anchor path is contained in its
    // undirected h-neighbourhood. Union over all minimum-depth targets.
    // At h=0 a target may itself be an existing anchor; fetch incident
    // edges with h=1 solely to recover exact existence, then rank at h=0.
    let neighbourhood=read_native_candidate_campaign_neighbourhood((db,consumer,campaign),seq,head,
        &seeds,bounds.graph_hops.max(1),10000,10000)?;
    if neighbourhood["truncated"]==true{return Err("candidate neighbourhood truncated; selection held".into());}
    let associations:Vec<Association>=serde_json::from_value(neighbourhood["associations"].clone())?;
    let graph=GapWorldGraph::from_associations(associations).map_err(|e|format!("{e:?}"))?;
    let pairs=frontier.residuals.iter().map(|r|(r.residual_ref.clone(),r.proposition_ref.clone())).collect::<Vec<_>>();
    let formal=inspect_consumer_formal_route_demands(db,consumer,&pairs)?;
    let (residuals,_)=bind_original_event_dependencies(&frontier.residuals,&graph,consumer,&formal).map_err(|e|format!("{e:?}"))?;
    frontier.residuals=residuals;
    // All supplied candidates are unattempted. Original already-read set
    // only excludes targets, not intermediate BFS nodes.
    let selection=Campaign::rank_candidates(bounds,&frontier,&graph,&BTreeSet::new(),candidates)?
        .ok_or("missing minimum-depth selection")?;
    let raw=read_native_candidate_route_origins((db,consumer,campaign),&selection.route,epoch,seq,head)?;
    let origins:BTreeSet<Origin>=raw.into_iter().map(serde_json::from_value).collect::<Result<_,_>>()?;
    let receipt=json!({"schema":"slr.recursive-route-selection.v2","consumer_ref":consumer,
        "bounds":bounds,"selection":selection,"origin_witnesses":origins,"native_route_epoch":epoch,
        "candidate_only":true,"proof_payment_created":false});
    Ok(IndexedArticlePlan::Selected{receipt,sequence:seq,head_ref:head.to_owned()})
}
