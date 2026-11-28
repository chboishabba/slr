//! Native bounded dependency worklist and symbolic composition. No runtime
//! implementation selection, dynamic Wikidata lookup or proof authority.
use serde_json::{Value,json};
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},fs,io::{Read,Write},path::{Path,PathBuf}};
use crate::{fetch_historical_zobject,ProviderError};
type R<T>=Result<T,ProviderError>;
fn err(s:&str)->ProviderError{ProviderError::InvalidInput(s.into())}
fn req(b:bool,s:&str)->R<()>{if b{Ok(())}else{Err(err(s))}}
fn text<'a>(v:&'a Value,k:&str)->R<&'a str>{v[k].as_str().filter(|s|!s.is_empty()).ok_or_else(||err(&format!("missing {k}")))}
fn zid(s:&str)->bool{s.strip_prefix('Z').is_some_and(|x|!x.is_empty()&&!x.starts_with('0')&&x.bytes().all(|b|b.is_ascii_digit()))}
fn reference(v:&Value)->Option<&str>{v.as_str().or_else(||match v["Z1K1"].as_str(){
    Some("Z9")=>v["Z9K1"].as_str(),Some("Z6")=>v["Z6K1"].as_str(),_=>None})}
fn digest(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn read(p:&Path)->R<Vec<u8>>{let mut b=vec![];fs::File::open(p)?.take((8<<20)+1).read_to_end(&mut b)?;req(b.len()<=8<<20,"object too large")?;Ok(b)}
fn load(p:&Path)->R<Value>{serde_json::from_slice(&read(p)?).map_err(|_|err("invalid JSON"))}
fn write_new(p:&Path,b:&[u8])->R<()>{
    if p.exists(){return req(read(p)?==b,"immutable cache collision");}
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(p)?;
    f.write_all(b)?;f.sync_all()?;Ok(())
}
fn pointer(p:&str,k:&str)->String{format!("{p}/{}",k.replace('~',"~0").replace('/',"~1"))}
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord)]
struct Edge{priority:u8,target:String,pointer:String,kind:&'static str}
fn push(out:&mut BTreeSet<Edge>,v:&Value,p:String,kind:&'static str,priority:u8){
    if let Some(z)=reference(v).filter(|s|zid(s)){out.insert(Edge{priority,target:z.into(),pointer:p,kind});}
}
fn walk(v:&Value,p:&str,out:&mut BTreeSet<Edge>){
    if let Some(o)=v.as_object(){
        let typ=reference(&v["Z1K1"]);
        if typ==Some("Z9"){push(out,v,p.into(),"explicit_reference",3);}
        for (k,x) in o{
            let q=pointer(p,k);
            match (typ,k.as_str()){
                (Some("Z8"),"Z8K4")|(Some("Z8"),"Z8K3")=>{
                    if let Some(items)=x.as_array(){
                        let (kind,priority)=if k=="Z8K4"{("implementation",0)}else{("tester",4)};
                        for (i,item) in items.iter().enumerate().skip(1){push(out,item,pointer(&q,&i.to_string()),kind,priority);}
                    }
                },
                (Some("Z7"),"Z7K1")=>push(out,x,q.clone(),"call_target",1),
                (Some("Z14"),"Z14K1")=>push(out,x,q.clone(),"implementation_owner",2),
                (Some("Z20"),"Z20K1")=>push(out,x,q.clone(),"tester_owner",2),
                (Some("Z4"),"Z4K3")=>push(out,x,q.clone(),"type_validator",3),
                (Some("Z4"),"Z4K4")=>push(out,x,q.clone(),"type_equality",3),
                (Some("Z3"),"Z3K1")=>push(out,x,q.clone(),"field_type",3),
                (Some("Z17"),"Z17K1")|(Some("Z8"),"Z8K2")=>push(out,x,q.clone(),"signature_type",3),
                (_,"Z1K1")=>push(out,x,q.clone(),"object_type",5),
                _=>{},
            }
            if !matches!(k.as_str(),"Z17K3"|"Z14K3"|"Z14K4"){walk(x,&q,out);}
        }
    }else if let Some(a)=v.as_array(){
        if let Some(head)=a.first(){push(out,head,pointer(p,"0"),"typed_list_head",5);}
        for (i,x) in a.iter().enumerate(){if x.is_object()||x.is_array(){walk(x,&pointer(p,&i.to_string()),out);}}
    }
}
fn edges(body:&Value)->BTreeSet<Edge>{let mut e=BTreeSet::new();walk(body,"/Z2K2",&mut e);e}
fn validate_object(root:&Path,row:&Value,as_of:&str)->R<Value>{
    let id=text(row,"function")?;
    req(zid(id)&&row["candidate_only"]==true&&row["as_of"]==as_of&&text(row,"timestamp")?<=as_of&&row["revision"].as_u64().is_some_and(|n|n>0),"foreign historical receipt")?;
    let path=root.join(text(row,"path")?).canonicalize()?;
    req(path.starts_with(root),"object path escapes root")?;
    let b=read(&path)?;
    req(row["byte_length"].as_u64()==Some(b.len() as u64)&&text(row,"sha256")?==digest(&b),"object bytes differ from receipt")?;
    let obj:Value=serde_json::from_slice(&b).map_err(|_|err("invalid Z object"))?;
    req(reference(&obj["Z1K1"])==Some("Z2")&&reference(&obj["Z2K1"])==Some(id),"foreign persistent object")?;
    Ok(obj["Z2K2"].clone())
}
/// Checkpoint is the immutable receipt/object pair. At most one network
/// acquisition per invocation; failed requests remain explicit debt.
pub fn resolve_historical_graph(repo:&Path,manifest:&Path,cache:&Path,new_limit:usize,max_depth:usize,max_nodes:usize)->R<Value>{
    resolve_historical_graph_targeted(repo,manifest,cache,new_limit,max_depth,max_nodes,None)
}
/// An explicit reachable dependency may be selected after an earlier
/// failed request. This does not grant permission to fetch an unrelated ZID.
pub fn resolve_historical_graph_targeted(repo:&Path,manifest:&Path,cache:&Path,new_limit:usize,
    max_depth:usize,max_nodes:usize,target:Option<&str>)->R<Value>{
    resolve_historical_graph_with_language(repo,manifest,cache,new_limit,max_depth,max_nodes,target,None)
}
/// Bind the explicit outer language reference into the acquisition universe.
/// It is a value dependency, not a fourth function root or assumed type.
pub fn resolve_historical_graph_with_language(repo:&Path,manifest:&Path,cache:&Path,new_limit:usize,
    max_depth:usize,max_nodes:usize,target:Option<&str>,language:Option<&str>)->R<Value>{
    req(language.map_or(true,zid),"invalid language reference")?;
    req(new_limit<=1&&max_depth<=16&&(3..=512).contains(&max_nodes),"invalid work bounds")?;
    req(target.map_or(true,|z|zid(z)&&new_limit==1),"explicit target requires one bounded request")?;
    let repo=repo.canonicalize()?;fs::create_dir_all(cache)?;let cache=cache.canonicalize()?;
    let m=load(manifest)?;
    req(m["schema"]=="slr.gwb-multiview-native-acquisition.v1"&&m["qid"]=="Q207","wrong seed manifest")?;
    let roots=m["historical_wikifunctions"].as_array().ok_or_else(||err("missing historical roots"))?;
    let as_of="2026-10-15T23:37:24Z";
    let mut rows=BTreeMap::<String,(Value,PathBuf)>::new();
    for row in roots{
        let id=text(row,"function")?.to_owned();validate_object(&repo,row,as_of)?;
        req(rows.insert(id,(row.clone(),repo.clone())).is_none(),"duplicate root receipt")?;
    }
    req(rows.keys().map(String::as_str).collect::<Vec<_>>()==vec!["Z35370","Z38053","Z38757"],"wrong root universe")?;
    let mut queue:BTreeSet<(u8,usize,String)>=rows.keys().map(|z|(0,0,z.clone())).collect();
    if let Some(z)=language{queue.insert((1,0,z.into()));}
    for entry in fs::read_dir(&cache)?{
        let path=entry?.path();
        if !path.file_name().and_then(|s|s.to_str()).is_some_and(|s|s.ends_with(".receipt.json")){continue;}
        let row=load(&path)?;validate_object(&cache,&row,as_of)?;
        let id=text(&row,"function")?.to_owned();
        req(!rows.contains_key(&id),"ambiguous cached object receipt")?;
        rows.insert(id,(row,cache.clone()));
    }
    let mut seen=BTreeSet::new();let mut pending=Vec::new();let mut nodes=BTreeMap::new();let mut links=Vec::new();let mut attempts=0;
    while let Some((priority,depth,id))=queue.pop_first(){
        if seen.contains(&id){continue;}
        if seen.len()>=max_nodes||depth>max_depth{pending.push(json!({"target":id,"depth":depth,"priority":priority,"reason":"bound"}));continue;}
        seen.insert(id.clone());
        if !rows.contains_key(&id)&&attempts<new_limit&&target.map_or(true,|z|z==id.as_str()){
            attempts+=1;
            match fetch_historical_zobject(&id,as_of){
                Ok(mut a)=>{
                    let name=format!("{}.{}.{}.json",a.object_id,a.revision,a.sha256);
                    write_new(&cache.join(&name),&a.bytes)?;
                    a.receipt["path"]=json!(name);
                    let b=serde_json::to_vec_pretty(&a.receipt).map_err(|_|err("receipt encoding"))?;
                    write_new(&cache.join(format!("{id}.receipt.json")),&b)?;
                    rows.insert(id.clone(),(a.receipt,cache.clone()));
                },
                Err(e)=>{pending.push(json!({"target":id,"depth":depth,"priority":priority,"reason":"acquisition_held","detail":e.to_string()}));continue;}
            }
        }
        let Some((row,dir))=rows.get(&id)else{pending.push(json!({"target":id,"depth":depth,"priority":priority,"reason":"not_acquired"}));continue;};
        let body=validate_object(dir,row,as_of)?;
        for e in edges(&body){
            links.push(json!({"source":id,"target":e.target,"pointer":e.pointer,"kind":e.kind,"priority":e.priority}));
            if e.target!=id&&!seen.contains(&e.target){queue.insert((e.priority,depth+1,e.target));}
        }
        nodes.insert(id.clone(),json!({"receipt":row,"body":body}));
    }
    pending.retain(|v|!nodes.contains_key(v["target"].as_str().unwrap_or("")));
    // Receipt inventory is separate from the bounded reachable graph. Bind
    // offline replay to the exact validated cache inputs, including unreached
    // receipts, so an older replay cannot masquerade as the current cache.
    let inventory:Vec<_>=rows.iter().map(|(id,(r,_))|json!({"id":id,"revision":r["revision"],"sha256":r["sha256"]})).collect();
    let inventory_bytes=serde_json::to_vec(&inventory).map_err(|_|err("inventory encoding"))?;
    Ok(json!({"schema":"slr.native-historical-zobject-graph.v1","as_of":as_of,
        "roots":["Z35370","Z38053","Z38757"],"nodes":nodes,"edges":links,"pending":pending,
        "explicit_language_dependency":language,"cache_inventory":inventory,"cache_inventory_sha256":digest(&inventory_bytes),"network_attempts":attempts,"requested_target":target,"candidate_only":true,"runtime_selection_paid":false,"world_truth_paid":false}))
}
/// Type-coordinate check for the canonical Abstract input representation.
/// This checks only the named type/list head and declared primitive field
/// shape. It does not execute Z4K3 validators, establish nominal subtype
/// relations, or resolve runtime language/entity meanings.
fn type_shape(nodes:&Value,decl:&Value,value:&Value,fuel:usize)->Value{
    if fuel==0{return json!({"status":"shape_bound"})}
    if reference(&decl["Z1K1"])==Some("Z7")&&reference(&decl["Z7K1"])==Some("Z881"){
        let ctor=&nodes["Z881"]["body"];
        if reference(&ctor["Z1K1"])!=Some("Z8")||reference(&ctor["Z8K2"])!=Some("Z4")||decl.as_object().map_or(true,|o|o.len()!=3){
            return json!({"status":"list_constructor_held","target":"Z881"})
        }
        let item=&decl["Z881K1"];
        let Some(item_id)=reference(item).filter(|z|zid(z))else{return json!({"status":"list_item_type_held"})};
        let Some(a)=value.as_array()else{return json!({"status":"list_representation_held"})};
        if a.first().and_then(reference)!=Some(item_id){return json!({"status":"list_head_mismatch","expected":item_id,"observed":a.first()})}
        // Empty lists still need the declared item type to exist.
        if reference(&nodes[item_id]["body"]["Z1K1"])!=Some("Z4"){return json!({"status":"type_definition_held","target":item_id})}
        let items:Vec<_>=a.iter().skip(1).map(|v|type_shape(nodes,item,v,fuel-1)).collect();
        let status=if items.iter().all(|x|x["status"]=="shape_match"){"shape_match"}else{"list_element_held"};
        return json!({"status":status,"constructor":"Z881","constructor_receipt":nodes["Z881"]["receipt"],"item_type":item_id,"items":items});
    }
    let Some(ty)=reference(decl).filter(|z|zid(z))else{return json!({"status":"dependent_type_held"})};
    let t=&nodes[ty]["body"];
    if reference(&t["Z1K1"])!=Some("Z4")||reference(&t["Z4K1"])!=Some(ty){
        return json!({"status":"type_definition_held","target":ty});
    }
    if reference(&value["Z1K1"])==Some("Z18"){return json!({"status":"argument_reference_held"})}
    if reference(&value["Z1K1"])==Some("Z7"){return json!({"status":"call_value_held"})}
    // Compact string literals that look like ZIDs are not silently treated
    // as resolved references. For nominal non-string types, require a
    // historical object before recursing on a persistent reference.
    let ref_id=if reference(&value["Z1K1"])==Some("Z9"){reference(value)}
        else if ty!="Z6"{value.as_str().filter(|z|zid(z))}else{None};
    if let Some(id)=ref_id.filter(|z|zid(z)){
        if nodes.get(id).is_none(){return json!({"status":"value_reference_held","target":id})}
        let inner=type_shape(nodes,decl,&nodes[id]["body"],fuel-1);
        return json!({"status":inner["status"],"resolved_reference":id,"receipt":nodes[id]["receipt"],"inner":inner});
    }
    if ty=="Z6"{
        let ok=value.is_string()||(reference(&value["Z1K1"])==Some("Z6")&&value["Z6K1"].is_string());
        return json!({"status":if ok{"shape_match"}else{"string_shape_held"},"type":ty,"type_receipt":nodes[ty]["receipt"],"validator":t["Z4K3"]})
    }
    if reference(&value["Z1K1"])!=Some(ty){return json!({"status":"nominal_shape_held","expected":ty,"observed":value["Z1K1"]})}
    let Some(fields)=t["Z4K2"].as_array()else{return json!({"status":"field_declarations_held","type":ty})};
    if fields.first().and_then(reference)!=Some("Z3"){return json!({"status":"field_declarations_held","type":ty})}
    let mut seen=BTreeSet::new();
    let mut checks=Vec::new();
    for field in fields.iter().skip(1){
        let Some(k)=reference(&field["Z3K2"])else{return json!({"status":"field_key_held","type":ty})};
        if reference(&field["Z1K1"])!=Some("Z3")||!seen.insert(k){return json!({"status":"field_declarations_held","type":ty})}
        let Some(v)=value.get(k)else{return json!({"status":"field_missing","type":ty,"key":k})};
        checks.push(json!({"key":k,"check":type_shape(nodes,&field["Z3K1"],v,fuel-1)}));
    }
    let exact=value.as_object().is_some_and(|o|o.len()==seen.len()+1);
    let status=if exact&&checks.iter().all(|x|x["check"]["status"]=="shape_match"){"shape_match"}else{"field_shape_held"};
    json!({"status":status,"type":ty,"type_receipt":nodes[ty]["receipt"],"validator":t["Z4K3"],"fields":checks})
}
/// Inspect the root arguments independently of the composition evaluator:
/// a missing nested function must not hide the original argument geometry.
pub fn inspect_abstract_call_types(graph:&Value,call:&Value,language:Option<&str>)->R<Value>{
    let id=reference(&call["Z7K1"]).ok_or_else(||err("missing call target"))?;
    let nodes=&graph["nodes"];let fun=&nodes[id]["body"];
    req(reference(&fun["Z1K1"])==Some("Z8")&&call_shape(call,id,fun),"root call shape held")?;
    let sig=fun["Z8K1"].as_array().ok_or_else(||err("signature held"))?;
    let mut args=Vec::new();
    for d in sig.iter().skip(1){
        let k=reference(&d["Z17K2"]).ok_or_else(||err("argument key held"))?;
        let original=&call[k];
        let bound=if reference(&original["Z1K1"])==Some("Z18")&&reference(&original["Z18K1"])==Some("Z825K2"){
            language.filter(|x|zid(x)).map(|z|json!({"Z1K1":"Z9","Z9K1":z})).unwrap_or_else(||original.clone())
        }else{original.clone()};
        args.push(json!({"key":k,"original":original,"bound":bound,"declared_type":d["Z17K1"],
            "shape":type_shape(nodes,&d["Z17K1"],&bound,16)}));
    }
    Ok(json!({"schema":"slr.native-abstract-type-shape.v1","function":id,"function_receipt":nodes[id]["receipt"],
        "arguments":args,"declared_return_type":fun["Z8K2"],"candidate_only":true,"type_check_paid":false,
        "validator_execution_paid":false,"runtime_selection_paid":false,"world_truth_paid":false}))
}
/// Audited restricted model of two exact historical image renderer bodies.
//// No source code execution; only this specific pinned body and a narrow
/// canonical argument domain. Unrecognized or modified code remains held.
/// The output is inert data, not trusted or sanitized HTML.
fn image_code_model(id:&str,imp:&str,nodes:&Value,bindings:&BTreeMap<String,Value>)->Option<Value>{
    if id!="Z36038"{return None}
    let raw=match imp{
        "Z36039"=>include_str!("../../../artifacts/gwb/native-dependency-cache/Z36039.280385.5d4727e1344304c30a4eb77a3b75ad0c9baf36e9f651b9b3871296757d350912.json"),
        "Z36040"=>include_str!("../../../artifacts/gwb/native-dependency-cache/Z36040.280386.3bf0bbaeff2ba150a91b3b744d83cd0ae25ac757255856ddd430be89cf8bf625.json"),
        _=>return None,
    };
    let pinned:Value=serde_json::from_str(raw).ok()?;
    let actual=&nodes[imp];
    if actual["body"]!=pinned["Z2K2"]||actual["receipt"]["sha256"]!=digest(raw.as_bytes())||
        actual["receipt"]["function"]!=imp{return None}
    let media=bindings.get("Z36038K1")?;
    if reference(&media["Z1K1"])!=Some("Z310")||media.as_object()?.len()!=2{return None}
    let mid=media["Z310K1"].as_str()?;
    let digits=mid.strip_prefix('M')?;
    if digits.is_empty()||!digits.bytes().all(|b|b.is_ascii_digit()){return None}
    // Only compact strings here: do not guess runtime object coercion.
    let alt=bindings.get("Z36038K2")?.as_str()?;
    let html=format!("<ext-wikilambda-image mid=\"{mid}\" alt=\"{alt}\" size=\"thumb\" />");
    Some(json!({"Z1K1":"Z89","Z89K1":html}))
}
/// Symbolic call-by-value subset with explicit restricted code models.
/// No arbitrary code or assumed builtins.
fn eval(v:&Value,env:&BTreeMap<String,Value>,nodes:&Value,fuel:&mut usize,stack:&mut BTreeSet<String>,trace:&mut Vec<Value>,choices:&BTreeMap<String,String>,frontier:&mut Value)->R<Value>{
    req(*fuel>0,"evaluation fuel exhausted")?;*fuel-=1;
    match reference(&v["Z1K1"]){
        Some("Z18")=>{
            let k=reference(&v["Z18K1"]).ok_or_else(||err("invalid argument reference"))?;
            env.get(k).cloned().ok_or_else(||err("unbound argument reference"))
        },
        Some("Z7")=>{
            let id=reference(&v["Z7K1"]).ok_or_else(||err("invalid call target"))?;
            req(zid(id),"dynamic call target held")?;
            let fun=&nodes[id]["body"];
            if reference(&fun["Z1K1"])!=Some("Z8"){
                *frontier=json!({"kind":if nodes.get(id).is_none(){"missing_function"}else{"foreign_function"},"function":id});
                return Err(err("function definition missing or foreign"));
            }
            let sig=fun["Z8K1"].as_array().ok_or_else(||err("signature held"))?;
            req(sig.first().and_then(reference)==Some("Z17"),"invalid argument list head")?;
            let mut bindings=BTreeMap::new();
            for d in sig.iter().skip(1){
                req(reference(&d["Z1K1"])==Some("Z17"),"argument declaration held")?;
                let key=reference(&d["Z17K2"]).ok_or_else(||err("invalid signature key"))?;
                let arg=v.get(key).ok_or_else(||err("missing call argument"))?;
                req(bindings.insert(key.to_owned(),eval(arg,env,nodes,fuel,stack,trace,choices,frontier)?).is_none(),"duplicate declaration")?;
            }
            req(v.as_object().is_some_and(|o|o.len()==bindings.len()+2),"extra call argument")?;
            let impls=fun["Z8K4"].as_array().ok_or_else(||err("implementation selection held"))?;
            req(impls.len()>=2&&reference(&impls[0])==Some("Z14"),"implementation list held")?;
            let mut listed=BTreeSet::new();
            for item in impls.iter().skip(1){
                let z=reference(item).filter(|z|zid(z)).ok_or_else(||err("invalid implementation reference"))?;
                req(listed.insert(z),"duplicate implementation reference")?;
            }
            let imp=if let Some(chosen)=choices.get(id){
                req(listed.contains(chosen.as_str()),"unlisted implementation choice")?;
                chosen.as_str()
            }else if listed.len()==1{
                *listed.iter().next().ok_or_else(||err("empty implementation list"))?
            }else{
                *frontier=json!({"kind":"implementation_choice","function":id,"listed":listed,"function_receipt":nodes[id]["receipt"]});
                return Err(err("nonunique implementation selection held"));
            };
            let body=&nodes[imp]["body"];
            if reference(&body["Z1K1"])!=Some("Z14")||reference(&body["Z14K1"])!=Some(id){
                *frontier=json!({"kind":if nodes.get(imp).is_none(){"missing_implementation"}else{"foreign_implementation"},"function":id,"implementation":imp});
                return Err(err("implementation missing or foreign"));
            }
            let composition=body.get("Z14K2").is_some_and(|x|!x.is_null())&&body.get("Z14K3").map_or(true,Value::is_null)&&body.get("Z14K4").map_or(true,Value::is_null);
            let model=if !composition{image_code_model(id,imp,nodes,&bindings)}else{None};
            if !composition&&model.is_none(){
                *frontier=json!({"kind":"unsupported_implementation","function":id,"implementation":imp,"code":!body["Z14K3"].is_null(),"builtin":!body["Z14K4"].is_null(),"implementation_receipt":nodes[imp]["receipt"]});
                return Err(err("code/builtin or unsupported implementation held"));
            }
            req(stack.insert(id.into()),"recursive call held")?;
            let declared_args:Vec<_>=sig.iter().skip(1).map(|d|{
                let shape=reference(&d["Z17K2"]).and_then(|k|bindings.get(k))
                    .map(|v|type_shape(nodes,&d["Z17K1"],v,16));
                json!({"key":d["Z17K2"],"declared_type":d["Z17K1"],"shape":shape})
            }).collect();
            trace.push(json!({"function":id,"implementation":imp,"function_receipt":nodes[id]["receipt"],"implementation_receipt":nodes[imp]["receipt"],
                "declared_arguments":declared_args,"declared_return_type":fun["Z8K2"],"bound_arguments":bindings,"type_check_paid":false,
                "execution_kind":if composition{"symbolic_composition"}else{"restricted_pinned_image_model"},
                "runtime_correspondence_paid":false}));
            let trace_index=trace.len()-1;
            let out=if let Some(value)=model{Ok(value)}else{eval(&body["Z14K2"],&bindings,nodes,fuel,stack,trace,choices,frontier)};
            if let Ok(value)=&out{
                trace[trace_index]["return_shape"]=type_shape(nodes,&fun["Z8K2"],value,16);
            }
            stack.remove(id);out
        },
        _=>{
            if let Some(a)=v.as_array(){return Ok(Value::Array(a.iter().map(|x|eval(x,env,nodes,fuel,stack,trace,choices,frontier)).collect::<R<Vec<_>>>()?));}
            if let Some(o)=v.as_object(){let mut result=serde_json::Map::new();for(k,x)in o{result.insert(k.clone(),eval(x,env,nodes,fuel,stack,trace,choices,frontier)?);}return Ok(Value::Object(result));}
            Ok(v.clone())
        }
    }
}
pub fn evaluate_composition_candidate(graph:&Value,expression:&Value)->Value{
    evaluate_composition_with_language(graph,expression,None)
}
/// The enclosing Abstract language argument is an explicit input, never
/// silently chosen. A language ZID is still a candidate, not a type proof.
pub fn evaluate_composition_with_language(graph:&Value,expression:&Value,language:Option<&str>)->Value{
    evaluate_selected(graph,expression,language,&BTreeMap::new())
}
fn evaluate_selected(graph:&Value,expression:&Value,language:Option<&str>,choices:&BTreeMap<String,String>)->Value{
    let mut fuel=4096;let mut trace=Vec::new();let mut frontier=Value::Null;
    let mut env=BTreeMap::new();
    let result=if language.map_or(true,zid){
        if let Some(z)=language{env.insert("Z825K2".into(),json!({"Z1K1":"Z9","Z9K1":z}));}
        eval(expression,&env,&graph["nodes"],&mut fuel,&mut BTreeSet::new(),&mut trace,choices,&mut frontier)
    }else{Err(err("invalid explicit language reference"))};
    let (value,held)=match result{Ok(v)=>(v,Value::Null),Err(e)=>(Value::Null,json!(e.to_string()))};
    json!({"schema":"slr.native-abstract-composition-candidate.v1","value":value,"held":held,
        "trace":trace,"frontier":frontier,"candidate_choices":choices,"explicit_language":language,"fuel_used":4096-fuel,"candidate_only":true,"type_check_paid":false,
        "runtime_selection_paid":false,"tester_acceptance_paid":false,"world_truth_paid":false})
}
/// Inventory exact historical tester ownership, input call shape and
/// comparator expression. A comparator is not an expected value by fiat.
fn call_shape(call:&Value,id:&str,fun:&Value)->bool{
    if reference(&call["Z1K1"])!=Some("Z7")||reference(&call["Z7K1"])!=Some(id){return false}
    let Some(sig)=fun["Z8K1"].as_array()else{return false};
    if sig.first().and_then(reference)!=Some("Z17"){return false}
    let mut keys=BTreeSet::new();
    for d in sig.iter().skip(1){
        if reference(&d["Z1K1"])!=Some("Z17"){return false}
        let Some(k)=reference(&d["Z17K2"])else{return false};
        if !keys.insert(k)||call.get(k).is_none(){return false}
    }
    call.as_object().is_some_and(|o|o.len()==keys.len()+2)
}
pub fn inspect_historical_tester_contracts(graph:&Value)->R<Value>{
    let nodes=graph["nodes"].as_object().ok_or_else(||err("missing graph nodes"))?;
    let mut contracts=Vec::new();
    for (id,node) in nodes{
        let fun=&node["body"];
        if reference(&fun["Z1K1"])!=Some("Z8"){continue}
        let Some(testers)=fun["Z8K3"].as_array()else{
            contracts.push(json!({"function":id,"status":"tester_list_held"}));continue
        };
        if testers.first().and_then(reference)!=Some("Z20"){
            contracts.push(json!({"function":id,"status":"tester_list_held"}));continue
        }
        let mut seen=BTreeSet::new();
        for (i,item) in testers.iter().enumerate().skip(1){
            let Some(t)=reference(item).filter(|x|zid(x))else{
                contracts.push(json!({"function":id,"index":i,"status":"invalid_tester_reference"}));continue
            };
            if !seen.insert(t){
                contracts.push(json!({"function":id,"tester":t,"index":i,"status":"duplicate_tester_reference"}));continue
            }
            let body=&graph["nodes"][t]["body"];
            let status=if !nodes.contains_key(t){"missing_tester"}
                else if reference(&body["Z1K1"])!=Some("Z20")||reference(&body["Z20K1"])!=Some(id.as_str()){"foreign_tester"}
                else if !call_shape(&body["Z20K2"],id,fun){"input_call_shape_held"}
                else if reference(&body["Z20K3"]["Z1K1"])!=Some("Z7"){"comparator_shape_held"}
                else{"recorded_contract"};
            contracts.push(json!({"function":id,"tester":t,"index":i,"status":status,
                "tester_pointer":format!("/Z2K2/Z8K3/{i}"),"function_receipt":node["receipt"],
                "tester_receipt":graph["nodes"][t]["receipt"],"input":body["Z20K2"],
                "comparator":body["Z20K3"],"comparator_target":reference(&body["Z20K3"]["Z7K1"]),
                "tester_acceptance_paid":false}));
        }
    }
    Ok(json!({"schema":"slr.native-historical-tester-contracts.v1","contracts":contracts,
        "candidate_only":true,"type_check_paid":false,"tester_acceptance_paid":false,"world_truth_paid":false}))
}
/// Prepare an invocation from the historical function signature and bind
/// the already computed value via a local argument reference. Never
/// reinterpret a computed value as executable syntax.
fn injected_call(nodes:&Value,partial:&Value,value:&Value)->R<(Value,BTreeMap<String,Value>)>{
    let id=reference(&partial["Z7K1"]).filter(|z|zid(z)).ok_or_else(||err("invalid injected call target"))?;
    req(reference(&partial["Z1K1"])==Some("Z7"),"not a partial call")?;
    let fun=&nodes[id]["body"];
    req(reference(&fun["Z1K1"])==Some("Z8"),"injected function definition held")?;
    let sig=fun["Z8K1"].as_array().ok_or_else(||err("injected signature held"))?;
    req(sig.first().and_then(reference)==Some("Z17")&&sig.len()>=2,"injected argument list held")?;
    let first=reference(&sig[1]["Z17K2"]).ok_or_else(||err("missing first argument key"))?;
    req(partial.get(first).is_none(),"first argument already supplied")?;
    // Reserved local binding: reject collisions rather than capture a
    // historical argument reference inside the original comparator.
    let local="SLR_INJECTED_RESULT";
    req(!partial.to_string().contains(local),"injection binding collision")?;
    let mut call=partial.clone();
    call.as_object_mut().ok_or_else(||err("partial call shape held"))?.insert(first.into(),json!({"Z1K1":"Z18","Z18K1":local}));
    req(call_shape(&call,id,fun),"injected call shape held")?;
    Ok((call,BTreeMap::from([(local.into(),value.clone())])))
}
fn run_injected(graph:&Value,partial:&Value,value:&Value,choices:&BTreeMap<String,String>)->Value{
    let nodes=&graph["nodes"];
    let id=reference(&partial["Z7K1"]);
    if let Some(id)=id{
        if nodes.get(id).is_none(){return json!({"held":"injected function not acquired","frontier":{"kind":"missing_function","function":id}})}
    }
    let (call,env)=match injected_call(nodes,partial,value){
        Ok(x)=>x,
        Err(e)=>return json!({"held":e.to_string(),"frontier":{"kind":"injection_contract_held","function":id}})
    };
    let mut fuel=4096;let mut trace=Vec::new();let mut frontier=Value::Null;
    let result=eval(&call,&env,nodes,&mut fuel,&mut BTreeSet::new(),&mut trace,choices,&mut frontier);
    let (value,held)=match result{Ok(x)=>(x,Value::Null),Err(e)=>(Value::Null,json!(e.to_string()))};
    json!({"value":value,"held":held,"frontier":frontier,"trace":trace,"injected_call":call,"fuel_used":4096-fuel})
}
fn boolean_reference(v:&Value)->Option<bool>{
    let id=v.as_str().or_else(||if v["Z1K1"]=="Z9"&&v.as_object().is_some_and(|o|o.len()==2){v["Z9K1"].as_str()}else{None});
    match id{Some("Z41")=>Some(true),Some("Z42")=>Some(false),_=>None}
}
fn boolean_coordinate(v:&Value)->Option<bool>{
    // Do not conflate a Z6 string containing "Z41" with a true object.
    if reference(&v["Z1K1"])==Some("Z40")&&v.as_object().is_some_and(|o|o.len()==2){
        boolean_reference(&v["Z40K1"])
    }else if v.is_object(){boolean_reference(v)}else{None}
}
/// Execute the historical root tester contracts through the existing
/// candidate evaluator. Z20K3 is a partial call; inject Z20K2 result into
/// its first declared argument. True/false is a candidate outcome only.
pub fn inspect_root_tester_runs(graph:&Value,budget:usize)->R<Value>{
    req((1..=64).contains(&budget),"invalid tester budget")?;
    let inventory=inspect_historical_tester_contracts(graph)?;
    let contracts=inventory["contracts"].as_array().ok_or_else(||err("missing tester contracts"))?;
    let roots=graph["roots"].as_array().ok_or_else(||err("missing roots"))?;
    let mut runs=Vec::new();let mut deferred=Vec::new();
    for contract in contracts.iter().filter(|c|roots.contains(&c["function"])){
        if runs.len()>=budget{deferred.push(contract.clone());continue}
        if contract["status"]!="recorded_contract"{
            runs.push(json!({"contract":contract,"status":"contract_held"}));continue
        }
        let input=evaluate_selected(graph,&contract["input"],None,&BTreeMap::new());
        if !input["held"].is_null(){
            runs.push(json!({"contract":contract,"status":"input_held","input_run":input}));continue
        }
        let comparator=run_injected(graph,&contract["comparator"],&input["value"],&BTreeMap::new());
        let status=if !comparator["held"].is_null(){"comparator_held"}
            else{match boolean_coordinate(&comparator["value"]){Some(true)=>"candidate_true",Some(false)=>"candidate_false",None=>"non_boolean_held"}};
        runs.push(json!({"contract":contract,"status":status,"input_run":input,"comparator_run":comparator,
            "tester_acceptance_paid":false}));
    }
    Ok(json!({"schema":"slr.native-root-tester-runs.v1","runs":runs,"deferred":deferred,
        "candidate_only":true,"runtime_selection_paid":false,"tester_acceptance_paid":false,"world_truth_paid":false}))
}
/// Execute unary historical Z4K3 validators on the explicit root arguments
/// where a concrete nominal type is declared. Validators return a value
/// or error, not a Boolean tester; do not treat either as certification.
pub fn inspect_root_validator_runs(graph:&Value,root_shapes:&[Value],budget:usize)->R<Value>{
    req((1..=64).contains(&budget),"invalid validator budget")?;
    let mut runs=Vec::new();let mut deferred=Vec::new();
    for shape in root_shapes{
        let args=shape["arguments"].as_array().ok_or_else(||err("missing argument shapes"))?;
        for arg in args{
            let coordinate=json!({"function":shape["function"],"argument":arg});
            if runs.len()>=budget{deferred.push(coordinate);continue}
            let Some(ty)=reference(&arg["declared_type"]).filter(|z|zid(z))else{
                runs.push(json!({"coordinate":coordinate,"status":"dependent_type_held"}));continue
            };
            let t=&graph["nodes"][ty]["body"];
            if reference(&t["Z1K1"])!=Some("Z4")||reference(&t["Z4K1"])!=Some(ty){
                runs.push(json!({"coordinate":coordinate,"status":"type_definition_held"}));continue
            }
            let Some(validator)=reference(&t["Z4K3"]).filter(|z|zid(z))else{
                runs.push(json!({"coordinate":coordinate,"status":"validator_declaration_held"}));continue
            };
            // No validation of unresolved references or unsupported shapes.
            if arg["shape"]["status"]!="shape_match"{
                runs.push(json!({"coordinate":coordinate,"validator":validator,"status":"input_shape_held"}));continue
            }
            let partial=json!({"Z1K1":"Z7","Z7K1":validator});
            let result=run_injected(graph,&partial,&arg["bound"],&BTreeMap::new());
            let status=if !result["held"].is_null(){"validator_held"}
                else if reference(&result["value"]["Z1K1"])==Some("Z5"){"candidate_error"}
                else if result["value"]==arg["bound"]{"candidate_value_returned"}
                else{"validator_result_held"};
            runs.push(json!({"coordinate":coordinate,"validator":validator,"type_receipt":graph["nodes"][ty]["receipt"],
                "status":status,"run":result,"type_check_paid":false}));
        }
    }
    Ok(json!({"schema":"slr.native-root-validator-runs.v1","runs":runs,"deferred":deferred,
        "candidate_only":true,"type_check_paid":false,"world_truth_paid":false}))
}
/// A static substitution on the original call AST. It does not invoke
/// any function, select a branch, or assert a call was reached at runtime.
fn substitute_coordinates(v:&Value,env:&BTreeMap<String,Value>,fuel:&mut usize)->R<Value>{
    req(*fuel>0,"static substitution bound")?;*fuel-=1;
    if reference(&v["Z1K1"])==Some("Z18"){
        let key=reference(&v["Z18K1"]).ok_or_else(||err("invalid static argument reference"))?;
        return env.get(key).cloned().ok_or_else(||err("unbound static argument reference"));
    }
    if let Some(a)=v.as_array(){return Ok(Value::Array(a.iter().map(|x|substitute_coordinates(x,env,fuel)).collect::<R<Vec<_>>>()?))}
    if let Some(o)=v.as_object(){
        let mut r=serde_json::Map::new();
        for (k,x) in o{r.insert(k.clone(),substitute_coordinates(x,env,fuel)?);}
        return Ok(Value::Object(r))
    }
    Ok(v.clone())
}
fn owned_call_at<'a>(nodes:&'a Value,imp:&str,owner:&str,path:&str,target:&str)->R<&'a Value>{
    let fun=&nodes[owner]["body"];
    let implementations=fun["Z8K4"].as_array().ok_or_else(||err("lookup owner implementation list held"))?;
    req(reference(&fun["Z1K1"])==Some("Z8")&&implementations.first().and_then(reference)==Some("Z14")&&implementations.iter().skip(1).any(|v|reference(v)==Some(imp)),"lookup implementation not listed")?;
    let body=&nodes[imp]["body"];
    req(reference(&body["Z1K1"])==Some("Z14")&&reference(&body["Z14K1"])==Some(owner),"lookup implementation ownership held")?;
    let call=body.pointer(path).ok_or_else(||err("lookup occurrence absent"))?;
    req(reference(&call["Z1K1"])==Some("Z7")&&reference(&call["Z7K1"])==Some(target),"lookup occurrence target mismatch")?;
    Ok(call)
}
/// Recover the original person-lead -> death predicate -> Wikidata
/// request coordinate through exact occurrence inverses. Preserve both
/// Z30120 listed implementations and their distinct Z6820 input list
/// heads. This is a static candidate request, not a runtime trace.
pub fn inspect_person_lookup_requests(graph:&Value,root:&Value)->R<Value>{
    let nodes=&graph["nodes"];
    let result=(||->R<Value>{
        req(call_shape(root,"Z38757",&nodes["Z38757"]["body"]),"person root call shape held")?;
        let subject=&root["Z38757K1"];
        req(reference(&subject["Z1K1"])==Some("Z6091")&&subject["Z6091K1"].as_str().is_some(),"person subject held")?;
        let p1="/Z14K2/Z37726K1/Z37464K1/Z32819K4/Z10216K1";
        let p2="/Z14K2/Z813K1/Z22220K1";
        let death=owned_call_at(nodes,"Z38758","Z38757",p1,"Z26696")?;
        let env=BTreeMap::from([("Z38757K1".into(),subject.clone())]);
        let bound_death=substitute_coordinates(death,&env,&mut 4096)?;
        req(call_shape(&bound_death,"Z26696",&nodes["Z26696"]["body"]),"death call shape held")?;
        let lookup=owned_call_at(nodes,"Z26703","Z26696",p2,"Z30120")?;
        let env=BTreeMap::from([("Z26696K1".into(),bound_death["Z26696K1"].clone())]);
        let bound=substitute_coordinates(lookup,&env,&mut 4096)?;
        let fun=&nodes["Z30120"]["body"];
        req(call_shape(&bound,"Z30120",fun),"lookup call shape held")?;
        let mut lookup_env=BTreeMap::new();
        let sig=fun["Z8K1"].as_array().ok_or_else(||err("lookup signature held"))?;
        for d in sig.iter().skip(1){
            let k=reference(&d["Z17K2"]).ok_or_else(||err("lookup signature key held"))?;
            lookup_env.insert(k.into(),bound[k].clone());
        }
        let implementations=fun["Z8K4"].as_array().ok_or_else(||err("lookup alternatives held"))?;
        req(implementations.first().and_then(reference)==Some("Z14"),"lookup alternative head held")?;
        let mut seen=BTreeSet::new();let mut alternatives=Vec::new();
        for item in implementations.iter().skip(1){
            let imp=reference(item).filter(|z|zid(z)).ok_or_else(||err("lookup implementation ref held"))?;
            req(seen.insert(imp),"duplicate lookup implementation")?;
            let path=match imp{
                "Z30197"=>"/Z14K2/Z822K1/Z811K1/Z803K2",
                "Z30121"=>"/Z14K2/Z24606K1",
                _=>{alternatives.push(json!({"implementation":imp,"status":"unmapped_alternative_held"}));continue}
            };
            let call=match owned_call_at(nodes,imp,"Z30120",path,"Z6820"){
                Ok(x)=>x,Err(e)=>{alternatives.push(json!({"implementation":imp,"status":"occurrence_held","detail":e.to_string()}));continue}
            };
            let request=substitute_coordinates(call,&lookup_env,&mut 4096)?;
            alternatives.push(json!({"implementation":imp,"implementation_receipt":nodes[imp]["receipt"],
                "pointer":format!("/Z2K2{path}"),"request":request,"request_sha256":digest(&serde_json::to_vec(&request).map_err(|_|err("request encoding"))?),
                "status":"static_request_only","result":null,"runtime_reached":false}));
        }
        Ok(json!({"subject":subject,"death_call":bound_death,"lookup_call":bound,"lookup_function_receipt":nodes["Z30120"]["receipt"],
            "source_occurrences":[{"implementation":"Z38758","pointer":format!("/Z2K2{p1}"),"receipt":nodes["Z38758"]["receipt"]},
                {"implementation":"Z26703","pointer":format!("/Z2K2{p2}"),"receipt":nodes["Z26703"]["receipt"]}],"alternatives":alternatives}))
    })();
    let (request,held)=match result{Ok(x)=>(x,Value::Null),Err(e)=>(Value::Null,json!(e.to_string()))};
    Ok(json!({"schema":"slr.native-person-lookup-requests.v1","request":request,"held":held,
        "cache_inventory_sha256":graph["cache_inventory_sha256"],"candidate_only":true,
        "runtime_lookup_paid":false,"source_query_licence_paid":false,"world_truth_paid":false}))
}
/// Reverse acquisition from actual evaluator holds. Do not schedule a
/// missing function/implementation unless the existing graph identifies
/// the same target as pending. Other holds remain visible, not fetches.
pub fn inspect_execution_demands(graph:&Value,answers:&[Value])->R<Value>{
    let pending=graph["pending"].as_array().ok_or_else(||err("missing pending graph"))?;
    let mut targets=BTreeMap::<String,Vec<Value>>::new();
    let mut non_acquisition=Vec::new();
    for (root,answer) in answers.iter().enumerate(){
        if answer["held"].is_null(){continue}
        let f=&answer["frontier"];
        let id=match f["kind"].as_str(){
            Some("missing_function")=>f["function"].as_str(),
            Some("missing_implementation")=>f["implementation"].as_str(),
            _=>None
        };
        let occurrence=json!({"root_index":root,"frontier":f,"held":answer["held"],"candidate_choices":answer["candidate_choices"],"demand_coordinate":answer["demand_coordinate"]});
        if let Some(id)=id.filter(|id|pending.iter().any(|p|p["target"].as_str()==Some(*id)&&p["reason"]=="not_acquired")){
            targets.entry(id.into()).or_default().push(occurrence);
        }else{non_acquisition.push(occurrence);}
    }
    let mut demands:Vec<_>=targets.into_iter().map(|(id,occurrences)|{
        let incoming:Vec<_>=graph["edges"].as_array().into_iter().flatten().filter(|e|e["target"].as_str()==Some(id.as_str())).cloned().collect();
        json!({"target":id,"occurrences":occurrences,"incoming_edges":incoming})
    }).collect();
    demands.sort_by(|a,b|b["occurrences"].as_array().map(Vec::len).cmp(&a["occurrences"].as_array().map(Vec::len)).then_with(||a["target"].as_str().cmp(&b["target"].as_str())));
    Ok(json!({"schema":"slr.native-abstract-execution-demands.v1","demands":demands,
        "non_acquisition_holds":non_acquisition,"cache_inventory_sha256":graph["cache_inventory_sha256"],
        "candidate_only":true,"runtime_selection_paid":false,"world_truth_paid":false}))
}
/// Enumerate the listed implementation alternatives reached by the symbolic
/// evaluator. This is a bounded candidate envelope, not runtime selection,
/// admissibility, type soundness, tester acceptance or a semantic licence.
/// Replay each assignment from the original expression; a hold is retained,
/// never treated as an alternative value. Assignments are global per function
/// for this diagnostic, not a claim about contextual Wikifunctions dispatch.
pub fn inspect_composition_envelope(graph:&Value,expression:&Value,language:Option<&str>,budget:usize)->R<Value>{
    explore_choices(budget,|choices|evaluate_selected(graph,expression,language,choices))
}
/// One deterministic bounded choice explorer for expression, tester and
/// independent lookup diagnostics. Never drop a held arm at the bound.
fn explore_choices<F>(budget:usize,mut evaluate:F)->R<Value>
where F:FnMut(&BTreeMap<String,String>)->Value{
    req((1..=64).contains(&budget),"invalid candidate envelope budget")?;
    let mut queue=std::collections::VecDeque::from([BTreeMap::<String,String>::new()]);
    let mut branches=Vec::new();
    let mut explored=0usize;
    while explored<budget{
        let Some(choices)=queue.pop_front()else{break};
        explored+=1;
        let mut answer=evaluate(&choices);
        answer["candidate_choices"]=json!(choices);
        if answer["frontier"]["kind"]=="implementation_choice"{
            let id=text(&answer["frontier"],"function")?;
            let listed=answer["frontier"]["listed"].as_array().ok_or_else(||err("invalid choice frontier"))?;
            req(!choices.contains_key(id)&&listed.len()>=2,"invalid repeated choice frontier")?;
            // Keep the parent held if its full child set cannot fit the
            // bounded queue. Never silently truncate the choice fibre.
            if explored+queue.len()+listed.len()>budget{
                branches.push(answer);
                continue;
            }
            for item in listed{
                let mut child=choices.clone();
                child.insert(id.into(),item.as_str().ok_or_else(||err("invalid choice"))?.into());
                queue.push_back(child);
            }
        }else{branches.push(answer);}
    }
    let complete=queue.is_empty()&&branches.iter().all(|b|b["held"].is_null());
    let equal=complete&&!branches.is_empty()&&branches.iter().all(|b|b["value"]==branches[0]["value"]);
    Ok(json!({"schema":"slr.native-abstract-candidate-envelope.v1","branches":branches,
        "explored":explored,"unexplored_assignments":queue,"symbolic_envelope_complete":complete,
        "symbolic_values_equal":equal,"candidate_only":true,"admissibility_paid":false,
        "type_check_paid":false,"tester_acceptance_paid":false,"runtime_selection_paid":false,
        "source_query_licence_paid":false,"world_truth_paid":false}))
}
/// Execute a recorded tester jointly under the same candidate choice map
/// on both the input and comparator sides. Choices encountered on either
/// side are expanded by the existing envelope explorer.
fn tester_candidate(graph:&Value,contract:&Value,choices:&BTreeMap<String,String>)->Value{
    let input=evaluate_selected(graph,&contract["input"],None,choices);
    if !input["held"].is_null(){
        return json!({"value":null,"held":input["held"],"frontier":input["frontier"],"stage":"input","input_run":input})
    }
    let comparator=run_injected(graph,&contract["comparator"],&input["value"],choices);
    let decoded=boolean_coordinate(&comparator["value"]);
    let held=if !comparator["held"].is_null(){comparator["held"].clone()}
        else if decoded.is_none(){json!("non_boolean_held")}else{Value::Null};
    json!({"value":if held.is_null(){json!(decoded)}else{Value::Null},"held":held,"frontier":comparator["frontier"],
        "stage":"comparator","input_run":input,"comparator_run":comparator,"tester_acceptance_paid":false})
}
pub fn inspect_root_tester_envelopes(graph:&Value,budget:usize)->R<Value>{
    req((1..=64).contains(&budget),"invalid tester envelope budget")?;
    let inventory=inspect_historical_tester_contracts(graph)?;
    let contracts=inventory["contracts"].as_array().ok_or_else(||err("missing tester contracts"))?;
    let roots=graph["roots"].as_array().ok_or_else(||err("missing roots"))?;
    let mut runs=Vec::new();
    // Only the bounded root tester cohort; no tester row silently dropped.
    let mut deferred=Vec::new();
    for c in contracts.iter().filter(|c|roots.contains(&c["function"])){
        if runs.len()>=16{deferred.push(c.clone());continue}
        if c["status"]!="recorded_contract"{runs.push(json!({"contract":c,"status":"contract_held"}));continue}
        let envelope=explore_choices(budget,|choices|tester_candidate(graph,c,choices))?;
        runs.push(json!({"contract":c,"envelope":envelope,"tester_acceptance_paid":false}));
    }
    Ok(json!({"schema":"slr.native-root-tester-envelopes.v1","runs":runs,"deferred":deferred,
        "candidate_only":true,"tester_acceptance_paid":false,"runtime_selection_paid":false,"world_truth_paid":false}))
}
/// Independently evaluate the statically reconstructed lookup coordinate.
/// This is not evidence that the enclosing root reached the lookup.
pub fn inspect_person_lookup_envelope(graph:&Value,request:&Value,budget:usize)->R<Value>{
    if !request["held"].is_null(){
        return Ok(json!({"status":"static_request_held","held":request["held"],"runtime_lookup_paid":false}))
    }
    let call=&request["request"]["lookup_call"];
    req(call_shape(call,"Z30120",&graph["nodes"]["Z30120"]["body"]),"lookup call shape held")?;
    let envelope=inspect_composition_envelope(graph,call,None,budget)?;
    Ok(json!({"schema":"slr.native-person-lookup-envelope.v1","envelope":envelope,
        "lookup_call":call,"cache_inventory_sha256":graph["cache_inventory_sha256"],
        "runtime_reached":false,"candidate_only":true,"runtime_lookup_paid":false,
        "source_query_licence_paid":false,"world_truth_paid":false}))
}
/// Union of actual bounded branch holds across root, tester and lookup
/// cohorts. Preserve cohort and branch coordinates in the reverse demand
/// receipt; never select an implementation to hide its missing arm.
pub fn inspect_branch_execution_demands(graph:&Value,roots:&[Value],testers:&Value,lookups:&[Value])->R<Value>{
    let mut answers=Vec::new();
    let mut append=|cohort:&str,index:usize,envelope:&Value|->R<()>{
        if envelope.is_null(){return Ok(())}
        let branches=envelope["branches"].as_array().ok_or_else(||err("missing envelope branches"))?;
        for (branch,answer) in branches.iter().enumerate(){
            let mut a=answer.clone();
            a["demand_coordinate"]=json!({"cohort":cohort,"index":index,"branch":branch});
            answers.push(a);
        }
        Ok(())
    };
    for (i,e) in roots.iter().enumerate(){append("root",i,e)?;}
    let runs=testers["runs"].as_array().ok_or_else(||err("missing tester runs"))?;
    for (i,r) in runs.iter().enumerate(){append("tester",i,&r["envelope"])?;}
    for (i,r) in lookups.iter().enumerate(){append("static_lookup",i,&r["envelope"])?;}
    inspect_execution_demands(graph,&answers)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn actual_root_dependencies(){
        let root:Value=serde_json::from_str(include_str!("../../../artifacts/gwb/native-zobjects/Z38757.326825.64ee066e2c1cf0f4a924b87b7fc87211d344517509141748da70a0e6cf6babe4.json")).unwrap();
        let e=edges(&root["Z2K2"]);
        for (id,kind) in [("Z38758","implementation"),("Z38759","tester"),("Z39656","tester"),("Z881","call_target")]{assert!(e.iter().any(|x|x.target==id&&x.kind==kind));}
    }
    #[test]fn pinned_image_model_rejects_modified_code_and_coercion(){
        let raw=include_str!("../../../artifacts/gwb/native-dependency-cache/Z36039.280385.5d4727e1344304c30a4eb77a3b75ad0c9baf36e9f651b9b3871296757d350912.json");
        let raw2=include_str!("../../../artifacts/gwb/native-dependency-cache/Z36040.280386.3bf0bbaeff2ba150a91b3b744d83cd0ae25ac757255856ddd430be89cf8bf625.json");
        let p:Value=serde_json::from_str(raw).unwrap();
        let p2:Value=serde_json::from_str(raw2).unwrap();
        let mut nodes=json!({
            "Z36039":{"body":p["Z2K2"],"receipt":{"function":"Z36039","sha256":digest(raw.as_bytes())}},
            "Z36040":{"body":p2["Z2K2"],"receipt":{"function":"Z36040","sha256":digest(raw2.as_bytes())}}
        });
        let mut args=BTreeMap::from([
            ("Z36038K1".into(),json!({"Z1K1":"Z310","Z310K1":"M585"})),
            ("Z36038K2".into(),json!("example"))
        ]);
        let a=image_code_model("Z36038","Z36039",&nodes,&args).unwrap();
        let b=image_code_model("Z36038","Z36040",&nodes,&args).unwrap();
        assert_eq!(a,b);
        assert_eq!(a["Z89K1"],"<ext-wikilambda-image mid=\"M585\" alt=\"example\" size=\"thumb\" />");
        nodes["Z36039"]["body"]["Z14K3"]["Z16K2"]=json!("modified");
        assert!(image_code_model("Z36038","Z36039",&nodes,&args).is_none());
        args.insert("Z36038K2".into(),json!({"Z1K1":"Z6","Z6K1":"example"}));
        assert!(image_code_model("Z36038","Z36040",&nodes,&args).is_none());
    }
    #[test]fn joint_tester_branches_preserve_both_implementation_choices(){
        let graph=json!({"nodes":{
            "Z100":{"body":{"Z1K1":"Z8","Z8K1":["Z17"],"Z8K4":["Z14","Z101","Z102"]}},
            "Z101":{"body":{"Z1K1":"Z14","Z14K1":"Z100","Z14K2":{"Z1K1":"Z40","Z40K1":"Z41"}}},
            "Z102":{"body":{"Z1K1":"Z14","Z14K1":"Z100","Z14K2":{"Z1K1":"Z40","Z40K1":"Z42"}}},
            "Z200":{"body":{"Z1K1":"Z8","Z8K1":["Z17",{"Z1K1":"Z17","Z17K2":"Z200K1"}],"Z8K4":["Z14","Z201"]}},
            "Z201":{"body":{"Z1K1":"Z14","Z14K1":"Z200","Z14K2":{"Z1K1":"Z18","Z18K1":"Z200K1"}}}
        }});
        let c=json!({"input":{"Z1K1":"Z7","Z7K1":"Z100"},"comparator":{"Z1K1":"Z7","Z7K1":"Z200"}});
        let r=explore_choices(3,|choices|tester_candidate(&graph,&c,choices)).unwrap();
        assert_eq!(r["symbolic_envelope_complete"],true);
        assert_eq!(r["symbolic_values_equal"],false);
        assert_eq!(r["branches"][0]["value"],true);
        assert_eq!(r["branches"][1]["value"],false);
        assert_eq!(r["branches"][0]["candidate_choices"]["Z100"],"Z101");
        assert_eq!(r["tester_acceptance_paid"],false);
        let held=explore_choices(2,|choices|tester_candidate(&graph,&c,choices)).unwrap();
        assert_eq!(held["symbolic_envelope_complete"],false);
    }
    #[test]fn branch_demands_keep_cohort_and_branch(){
        let graph=json!({"pending":[{"target":"Z6820","reason":"not_acquired"}],"edges":[]});
        let e=json!({"branches":[{"held":"missing","frontier":{"kind":"missing_function","function":"Z6820"},"candidate_choices":{"Z30120":"Z30197"}}]});
        let r=inspect_branch_execution_demands(&graph,&[],&json!({"runs":[]}),&[json!({"envelope":e})]).unwrap();
        assert_eq!(r["demands"][0]["target"],"Z6820");
        assert_eq!(r["demands"][0]["occurrences"][0]["demand_coordinate"]["cohort"],"static_lookup");
        assert_eq!(r["demands"][0]["occurrences"][0]["candidate_choices"]["Z30120"],"Z30197");
    }
    #[test]fn static_lookup_substitution_is_not_evaluation(){
        let v=json!({"Z1K1":"Z7","Z7K1":"Z6820","Z6820K1":["Z6091",{"Z1K1":"Z18","Z18K1":"Z30120K1"}]});
        let env=BTreeMap::from([("Z30120K1".into(),json!({"Z1K1":"Z6091","Z6091K1":"Q207"}))]);
        let result=substitute_coordinates(&v,&env,&mut 64).unwrap();
        assert_eq!(result["Z7K1"],"Z6820");
        assert_eq!(result["Z6820K1"][1]["Z6091K1"],"Q207");
        assert!(substitute_coordinates(&v,&BTreeMap::new(),&mut 64).is_err());
        assert!(substitute_coordinates(&v,&env,&mut 1).is_err());
    }
    #[test]fn comparator_injection_uses_first_declared_key_and_value_not_code(){
        let nodes=json!({"Z100":{"body":{"Z1K1":"Z8","Z8K1":["Z17",{"Z1K1":"Z17","Z17K2":"Z100K7"},{"Z1K1":"Z17","Z17K2":"Z100K2"}],"Z8K4":["Z14","Z101"]}},
            "Z101":{"body":{"Z1K1":"Z14","Z14K1":"Z100","Z14K2":{"Z1K1":"Z18","Z18K1":"Z100K7"}}}});
        let graph=json!({"nodes":nodes});
        let partial=json!({"Z1K1":"Z7","Z7K1":"Z100","Z100K2":"expected"});
        let value=json!({"Z1K1":"Z7","Z7K1":"Z999"});
        let r=run_injected(&graph,&partial,&value,&BTreeMap::new());
        assert_eq!(r["value"],value);
        assert!(r["held"].is_null());
        let mut bad=partial.clone();bad["Z100K7"]=json!("already supplied");
        assert!(!run_injected(&graph,&bad,&value,&BTreeMap::new())["held"].is_null());
        assert_eq!(boolean_coordinate(&json!({"Z1K1":"Z40","Z40K1":"Z41"})),Some(true));
        assert_eq!(boolean_coordinate(&json!({"Z1K1":"Z9","Z9K1":"Z42"})),Some(false));
        assert_eq!(boolean_coordinate(&json!("Z42")),None);
        assert_eq!(boolean_coordinate(&json!({"Z1K1":"Z6","Z6K1":"Z41"})),None);
        assert_eq!(boolean_coordinate(&json!(true)),None);
    }
    #[test]fn demands_only_schedule_reachable_pending_execution_targets(){
        let graph=json!({"pending":[{"target":"Z813","reason":"not_acquired"}],
            "edges":[{"source":"Z26703","target":"Z813","pointer":"/Z2K2/Z14K2/Z7K1"}]});
        let answers=vec![
            json!({"held":"missing","frontier":{"kind":"missing_function","function":"Z813"}}),
            json!({"held":"missing","frontier":{"kind":"missing_function","function":"Z999"}}),
            json!({"held":"unsupported","frontier":{"kind":"unsupported_implementation","implementation":"Z813"}})
        ];
        let r=inspect_execution_demands(&graph,&answers).unwrap();
        assert_eq!(r["demands"].as_array().unwrap().len(),1);
        assert_eq!(r["demands"][0]["target"],"Z813");
        assert_eq!(r["demands"][0]["incoming_edges"][0]["source"],"Z26703");
        assert_eq!(r["non_acquisition_holds"].as_array().unwrap().len(),2);
    }
    #[test]fn explicit_type_shape_preserves_list_elements_and_unresolved_reference(){
        let nodes=json!({
            "Z6":{"body":{"Z1K1":"Z4","Z4K1":"Z6","Z4K3":"Z106"}},
            "Z6091":{"body":{"Z1K1":"Z4","Z4K1":"Z6091","Z4K2":["Z3",{"Z1K1":"Z3","Z3K1":"Z6","Z3K2":"Z6091K1"}],"Z4K3":"Z101"}},
            "Z881":{"body":{"Z1K1":"Z8","Z8K2":"Z4"}},
            "Z60":{"body":{"Z1K1":"Z4","Z4K1":"Z60","Z4K2":["Z3",{"Z1K1":"Z3","Z3K1":"Z6","Z3K2":"Z60K1"}]}}
        });
        let decl=json!({"Z1K1":"Z7","Z7K1":"Z881","Z881K1":"Z6091"});
        let item=json!({"Z1K1":"Z6091","Z6091K1":"Q207"});
        assert_eq!(type_shape(&nodes,&decl,&json!(["Z6091",item]),16)["status"],"shape_match");
        assert_eq!(type_shape(&nodes,&decl,&json!(["Z60",item]),16)["status"],"list_head_mismatch");
        assert_eq!(type_shape(&nodes,&decl,&json!(["Z6091",{"Z1K1":"Z6091"}]),16)["status"],"list_element_held");
        assert_eq!(type_shape(&nodes,&json!("Z60"),&json!({"Z1K1":"Z9","Z9K1":"Z1002"}),16)["status"],"value_reference_held");
        assert_eq!(type_shape(&nodes,&json!("Z6091"),&json!({"Z1K1":"Z6091","Z6091K1":7}),16)["status"],"field_shape_held");
    }
    #[test]fn type_validator_and_field_dependencies_are_explicit(){
        let e=edges(&json!({"Z1K1":"Z4","Z4K3":"Z101","Z4K4":"Z877","Z4K2":["Z3",{"Z1K1":"Z3","Z3K1":"Z6"}]}));
        for (id,kind) in [("Z101","type_validator"),("Z877","type_equality"),("Z6","field_type")]{
            assert!(e.iter().any(|x|x.target==id&&x.kind==kind));
        }
    }
    #[test]fn historical_tester_contracts_hold_on_foreign_and_missing(){
        let mut g=json!({"nodes":{
            "Z100":{"body":{"Z1K1":"Z8","Z8K1":["Z17",{"Z1K1":"Z17","Z17K2":"Z100K1"}],"Z8K3":["Z20","Z101","Z102"]}},
            "Z101":{"body":{"Z1K1":"Z20","Z20K1":"Z100","Z20K2":{"Z1K1":"Z7","Z7K1":"Z100","Z100K1":"arg"},"Z20K3":{"Z1K1":"Z7","Z7K1":"Z877"}}}
        }});
        let r=inspect_historical_tester_contracts(&g).unwrap();
        assert_eq!(r["contracts"][0]["status"],"recorded_contract");
        assert_eq!(r["contracts"][1]["status"],"missing_tester");
        assert_eq!(r["tester_acceptance_paid"],false);
        g["nodes"]["Z101"]["body"]["Z20K1"]=json!("Z999");
        assert_eq!(inspect_historical_tester_contracts(&g).unwrap()["contracts"][0]["status"],"foreign_tester");
        g["nodes"]["Z101"]["body"]["Z20K1"]=json!("Z100");
        g["nodes"]["Z101"]["body"]["Z20K2"].as_object_mut().unwrap().remove("Z100K1");
        assert_eq!(inspect_historical_tester_contracts(&g).unwrap()["contracts"][0]["status"],"input_call_shape_held");
    }
    #[test]fn bounded_choice_envelope_preserves_alternatives_and_holds(){
        let mut g=json!({"nodes":{
            "Z100":{"body":{"Z1K1":"Z8","Z8K1":["Z17"],"Z8K4":["Z14","Z102","Z101"]}},
            "Z101":{"body":{"Z1K1":"Z14","Z14K1":"Z100","Z14K2":"one"}},
            "Z102":{"body":{"Z1K1":"Z14","Z14K1":"Z100","Z14K2":"two"}}
        }});
        let x=json!({"Z1K1":"Z7","Z7K1":"Z100"});
        let r=inspect_composition_envelope(&g,&x,None,3).unwrap();
        assert_eq!(r["symbolic_envelope_complete"],true);
        assert_eq!(r["symbolic_values_equal"],false);
        assert_eq!(r["branches"][0]["value"],"one");
        assert_eq!(r["branches"][1]["value"],"two");
        assert_eq!(inspect_composition_envelope(&g,&x,None,2).unwrap()["symbolic_envelope_complete"],false);
        g["nodes"]["Z102"]["body"]["Z14K2"]=json!("one");
        assert_eq!(inspect_composition_envelope(&g,&x,None,3).unwrap()["symbolic_values_equal"],true);
        g["nodes"].as_object_mut().unwrap().remove("Z102");
        let r=inspect_composition_envelope(&g,&x,None,3).unwrap();
        assert_eq!(r["symbolic_values_equal"],false);
        assert_eq!(r["branches"][1]["frontier"]["kind"],"missing_implementation");
        assert_eq!(r["branches"][1]["frontier"]["implementation"],"Z102");
        assert_eq!(r["source_query_licence_paid"],false);
    }
    #[test]fn composition_and_foreign_owner(){
        let mut g=json!({"nodes":{"Z100":{"body":{"Z1K1":"Z8","Z8K1":["Z17",{"Z1K1":"Z17","Z17K2":"Z100K1"}],"Z8K4":["Z14","Z101"]}},
            "Z101":{"body":{"Z1K1":"Z14","Z14K1":"Z100","Z14K2":{"Z1K1":"Z18","Z18K1":"Z100K1"}}}}});
        let x=json!({"Z1K1":"Z7","Z7K1":"Z100","Z100K1":"literal"});
        assert_eq!(evaluate_composition_candidate(&g,&x)["value"],"literal");
        g["nodes"]["Z101"]["body"]["Z14K1"]=json!("Z200");
        assert!(!evaluate_composition_candidate(&g,&x)["held"].is_null());
    }
}
