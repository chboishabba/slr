//! Generic exact finite set-incidence transpose. A coordinate is stored once;
//! owner restrictions preserve original occurrence keys. This is not a
//! multiset codec: callers must include occurrence identity where needed.
use std::collections::{BTreeMap,BTreeSet};

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct SharedIncidence<Owner:Ord,Coordinate:Ord>{
    owners:BTreeSet<Owner>,
    coordinates:BTreeMap<Coordinate,BTreeSet<Owner>>,
}

impl<Owner:Ord+Clone,Coordinate:Ord+Clone> SharedIncidence<Owner,Coordinate>{
    pub fn from_rows(rows:impl IntoIterator<Item=(Owner,BTreeSet<Coordinate>)>)->Option<Self>{
        let mut owners=BTreeSet::new();
        let mut coordinates=BTreeMap::<Coordinate,BTreeSet<Owner>>::new();
        for (owner,row) in rows{
            if !owners.insert(owner.clone()){return None;}
            for c in row{coordinates.entry(c).or_default().insert(owner.clone());}
        }
        Some(Self{owners,coordinates})
    }
    pub fn owners(&self)->&BTreeSet<Owner>{&self.owners}
    pub fn coordinates(&self)->&BTreeMap<Coordinate,BTreeSet<Owner>>{&self.coordinates}
    /// Direct posting-list query; unknown coordinate has no recorded owners.
    /// This is exact only for this constructed finite incidence universe.
    pub fn owners_for(&self,coordinate:&Coordinate)->Option<&BTreeSet<Owner>>{
        self.coordinates.get(coordinate)
    }
    /// Conjunctive restriction: an empty demand retains the full owner
    /// universe (including empty rows), missing coordinate returns empty.
    pub fn owners_matching_all<'a>(&self,coordinates:impl IntoIterator<Item=&'a Coordinate>)->BTreeSet<Owner>
        where Coordinate:'a{
        let mut selected:Option<BTreeSet<Owner>>=None;
        for c in coordinates{
            let Some(posting)=self.owners_for(c) else{return BTreeSet::new();};
            selected=Some(match selected{
                None=>posting.clone(),
                Some(old)=>old.intersection(posting).cloned().collect(),
            });
            if selected.as_ref().is_some_and(BTreeSet::is_empty){break;}
        }
        selected.unwrap_or_else(||self.owners.clone())
    }
    pub fn row(&self,owner:&Owner)->Option<BTreeSet<Coordinate>>{
        if !self.owners.contains(owner){return None;}
        Some(self.coordinates.iter().filter(|(_,os)|os.contains(owner))
            .map(|(c,_)|c.clone()).collect())
    }
    /// Restriction of the incidence, not a fresh semantic join. Empty
    /// owner rows are retained; no coordinate with empty support survives.
    pub fn restrict(&self,owners:&BTreeSet<Owner>)->Option<Self>{
        if !owners.is_subset(&self.owners){return None;}
        let coordinates=self.coordinates.iter().filter_map(|(c,os)|{
            let support=os.intersection(owners).cloned().collect::<BTreeSet<_>>();
            (!support.is_empty()).then(||(c.clone(),support))
        }).collect();
        Some(Self{owners:owners.clone(),coordinates})
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn transpose_inverse_and_restriction_commute_with_original_rows(){
        let a=BTreeSet::from([("role",0),("role",1)]);
        let b=BTreeSet::from([("role",1),("negative",0)]);
        let empty=BTreeSet::new();
        let rows=[("a",a.clone()),("b",b.clone()),("empty",empty.clone())];
        let i=SharedIncidence::from_rows(rows.clone()).unwrap();
        assert_eq!(i.coordinates().len(),3);
        assert_eq!(i.owners_matching_all([&("role",1)]),BTreeSet::from(["a","b"]));
        assert_eq!(i.owners_matching_all([&("role",1),&("negative",0)]),BTreeSet::from(["b"]));
        assert!(i.owners_matching_all([&("unknown",0)]).is_empty());
        assert_eq!(i.owners_matching_all(std::iter::empty()),i.owners().clone());
        assert_eq!(i.row(&"a"),Some(a.clone()));
        assert_eq!(i.row(&"b"),Some(b));
        assert_eq!(i.row(&"empty"),Some(empty.clone()));
        assert_eq!(i.row(&"outside"),None);
        let selected=BTreeSet::from(["a","empty"]);
        let restricted=i.restrict(&selected).unwrap();
        assert_eq!(restricted,SharedIncidence::from_rows([("a",a),("empty",empty)]).unwrap());
        assert!(i.restrict(&BTreeSet::from(["outside"])).is_none());
        assert!(SharedIncidence::from_rows([rows[0].clone(),rows[0].clone()]).is_none());
    }
}
