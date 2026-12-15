//! Shared source-local mention observations. Lexical equivalence is not
//! identity. Original witness objects stay in the immutable source shard.
use sensiblaw_core::{SymbolTable,shared_incidence::SharedIncidence};
use serde_json::{json,Value};
use std::collections::{BTreeMap,BTreeSet};

type Row=(u32,usize,usize,usize,u64,u64,usize,bool,bool,usize);
type Signature=Vec<u32>;

#[derive(Default)]
pub(crate) struct MentionFibreBuilder{
    symbols:SymbolTable,
    signatures:Vec<Signature>,
    signature_ids:BTreeMap<Signature,usize>,
    role_signatures:Vec<Vec<(usize,usize)>>,
    role_signature_ids:BTreeMap<Vec<(usize,usize)>,usize>,
    rows:Vec<Row>,
    normalized:Vec<(usize,BTreeSet<String>)>,
    label_counts:BTreeMap<String,usize>,
    spans:BTreeMap<usize,Vec<(u64,u64)>>,
    page_count:usize,
    nominal_count:usize,
    unknown_witness_count:usize,
    acquisition_keys:BTreeSet<String>,
}
pub(crate) fn observed_mention_labels(d:&Value)->Result<(BTreeSet<String>,bool,bool),String>{
        let mut labels=BTreeSet::new();let mut nominal=false;
        let unknown=d["mention_witnesses"].as_array().is_none();
        for w in d["mention_witnesses"].as_array().into_iter().flatten(){
            match w["kind"].as_str(){
                Some("original_nominal_span")=>{nominal=true;},
                Some("original_parser_entity")=>{
                    let l=w["label_ref"].as_str().ok_or("missing parser entity label")?;
                    labels.insert(l.to_owned());
                },
                _=>{} // original full witness stays in the shard.
            }
        }
    Ok((labels,nominal,unknown))
}

impl MentionFibreBuilder{
    fn symbol(&mut self,s:&str)->Result<u32,String>{
        if self.symbols.len()>=u32::MAX as usize{return Err("symbol universe exhausted".into());}
        Ok(self.symbols.intern(s))
    }
    pub(crate) fn observe(&mut self,window:usize,ordinal:usize,region:usize,region_start:u64,d:&Value,
        role_support:Vec<(usize,usize)>)->Result<(),String>{
        let coord=&d["original_coordinate"];
        let literal=coord["literal"].as_str().ok_or("missing mention literal")?;
        if d["candidate_search_literal"]!=literal{return Err("mention literal mismatch".into());}
        let start=coord["span"][0].as_u64().ok_or("invalid mention start")?;
        let end=coord["span"][1].as_u64().ok_or("invalid mention end")?;
        if start<region_start||start>=end{return Err("invalid local mention span".into());}
        let page=d["page_search_candidate"].as_bool().ok_or("missing page eligibility")?;
        let (labels,nominal,unknown)=observed_mention_labels(d)?;
        let mut signature=Vec::new();
        for label in labels{
            *self.label_counts.entry(label.clone()).or_default()+=1;
            signature.push(self.symbol(&label)?);
        }
        signature.sort_unstable();
        let sig=if let Some(&id)=self.signature_ids.get(&signature){id}else{
            let id=self.signatures.len();self.signatures.push(signature.clone());self.signature_ids.insert(signature,id);id
        };
        let literal_id=self.symbol(literal)?;
        let normalized=literal.to_lowercase();
        self.normalized.push((self.rows.len(),BTreeSet::from([normalized.clone()])));
        if role_support.windows(2).any(|p|p[0]>=p[1]){return Err("invalid ordered role support".into());}
        let role_sig=if let Some(&id)=self.role_signature_ids.get(&role_support){id}else{
            let id=self.role_signatures.len();self.role_signatures.push(role_support.clone());
            self.role_signature_ids.insert(role_support,id);id
        };
        self.rows.push((literal_id,window,ordinal,region,start-region_start,end-region_start,sig,page,nominal,role_sig));
        self.spans.entry(region).or_default().push((start,end));
        self.page_count+=page as usize;self.nominal_count+=nominal as usize;
        self.unknown_witness_count+=unknown as usize;
        if page{self.acquisition_keys.insert(normalized);}
        Ok(())
    }

    pub(crate) fn finish(mut self)->Result<Value,String>{
        let incidence=SharedIncidence::from_rows(self.normalized).ok_or("duplicate occurrence")?;
        let mut groups=Vec::new();
        // Sort by exact normalized literal; one group contains all original
        // occurrences, not an equivalence class of referents.
        let mut symbols=self.symbols;
        for (literal,ids) in incidence.coordinates(){
            if symbols.len()>=u32::MAX as usize{return Err("symbol universe exhausted".into());}
            groups.push((symbols.intern(literal),ids.iter().copied().collect::<Vec<_>>()));
        }
        let mut overlaps=0u64;let mut components=0usize;
        for spans in self.spans.values_mut(){
            spans.sort_unstable();let mut active=BTreeMap::<u64,u64>::new();let mut n=0u64;let mut right=0;
            for &(a,b) in spans.iter(){
                while let Some((&end,&count))=active.first_key_value(){
                    if end>a{break;}active.remove(&end);n-=count;
                }
                overlaps=overlaps.checked_add(n).ok_or("overlap count overflow")?;
                if a>=right{components+=1;}
                right=right.max(b);*active.entry(b).or_default()+=1;n+=1;
            }
        }
        Ok(json!({"schema":"slr.shared-source-mention-fibre.v1",
            "symbols":symbols.values(),"label_signatures":self.signatures,
            "local_relation_role_support_signatures":self.role_signatures,
            "occurrence_columns":["literal_symbol","window_ordinal","original_demand_ordinal","global_region_ordinal",
                "relative_start","relative_end","label_signature","page_search_candidate","nominal_shape_observed","local_relation_role_support_signature"],
            "occurrences":self.rows,"normalized_groups":groups,
            "metrics":{"occurrences":incidence.owners().len(),"distinct_normalized_literals":groups.len(),
                "distinct_exact_literals":self.rows.iter().map(|r|r.0).collect::<BTreeSet<_>>().len(),
                "page_search_eligible_occurrences":self.page_count,"page_search_ineligible_occurrences":self.rows.len()-self.page_count,
                "distinct_page_search_literal_keys":self.acquisition_keys.len(),"nominal_shape_occurrences":self.nominal_count,
                "missing_witness_inventory_occurrences":self.unknown_witness_count,
                "occurrences_with_recorded_role_containment":self.rows.iter().filter(|r|!self.role_signatures[r.9].is_empty()).count(),
                "recorded_role_containment_incidences":self.rows.iter().map(|r|self.role_signatures[r.9].len()).sum::<usize>(),
                "parser_entity_label_incidence_counts":self.label_counts,
                "overlap_pairs":overlaps,"overlap_connected_components_including_singletons":components},
            "normalized_literal_equality_is_identity":false,"semantic_omission_authorized":false,
            "identity_paid":false,"provider_acquisition_authorized":false}))
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn repeated_and_overlapping_mentions_are_not_collapsed_into_identity(){
        let mut f=MentionFibreBuilder::default();
        let make=|s:&str,a:u64,b:u64,label:&str,page:bool|json!({"original_coordinate":{"literal":s,"span":[a,b]},
            "candidate_search_literal":s,"page_search_candidate":page,
            "mention_witnesses":[{"kind":"original_parser_entity","label_ref":label}]});
        f.observe(0,0,0,0,&make("Bush",0,4,"PERSON",true),vec![(0,1)]).unwrap();
        f.observe(0,1,0,0,&make("Bush Jr",0,7,"PERSON",true),vec![(0,1)]).unwrap();
        f.observe(1,0,1,10,&make("BUSH",10,14,"ORG",true),vec![]).unwrap();
        f.observe(1,1,1,10,&make("$10",15,18,"MONEY",false),vec![]).unwrap();
        let v=f.finish().unwrap();
        assert_eq!(v["metrics"]["occurrences"],4);
        assert_eq!(v["metrics"]["distinct_normalized_literals"],3);
        assert_eq!(v["metrics"]["distinct_exact_literals"],4);
        assert_eq!(v["metrics"]["distinct_page_search_literal_keys"],2);
        assert_eq!(v["metrics"]["overlap_pairs"],1);
        assert_eq!(v["metrics"]["overlap_connected_components_including_singletons"],3);
        assert_eq!(v["identity_paid"],false);
    }
}
