use sensiblaw_formal_proof_bridge::register_reviewed_pnf_demand;

fn required_arg(args: &[String], index: usize, name: &'static str) -> Result<String, String> {
    args.get(index)
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("missing {name}"))
}

fn sanitize(value: &str) -> String {
    value.replace('\n', " ").replace('\r', " ").replace('\t', " ")
}

fn main() -> Result<(), String> {
    let args = std::env::args().collect::<Vec<_>>();
    if !(4..=5).contains(&args.len()) {
        return Err(
            "usage: materialize_mabo_formal_demand \
<obligation_ref> <pnf_revision_ref> <residual_ref> [<existing_da51_address|->]"
                .into(),
        );
    }

    let obligation_ref = required_arg(&args, 1, "obligation_ref")?;
    let pnf_revision_ref = required_arg(&args, 2, "pnf_revision_ref")?;
    let residual_ref = required_arg(&args, 3, "residual_ref")?;
    let da51_address = args
        .get(4)
        .map(String::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty() && *value != "-")
        .map(str::to_owned);

    let database_url = std::env::var("DATABASE_URL")
        .map_err(|_| "DATABASE_URL must identify the existing SLR PostgreSQL store".to_string())?;
    let r=register_reviewed_pnf_demand(&database_url,&obligation_ref,&residual_ref,Some(&pnf_revision_ref),da51_address.clone())?;
    let d=&r.demand;
    let demand_ref=&d.demand_ref;
    let controversy_ref=&r.controversy_ref;
    let consumer_ref=&d.consumer_ref;
    let proposition_ref=d.proposition_ref.as_deref().ok_or("missing proposition")?;
    let source_revision_ref=d.source_revision_refs.first().ok_or("missing source revision")?;
    let statement_digest=&d.statement_digest;
    let query=&r.route_query;
    let obligation_kind_ref=&r.obligation_kind_ref;
    let required_by=&r.required_by;
    println!("formal_demand_ref\t{demand_ref}");
    println!("obligation_ref\t{obligation_ref}");
    println!("controversy_ref\t{controversy_ref}");
    println!("residual_ref\t{residual_ref}");
    println!("pnf_revision_ref\t{pnf_revision_ref}");
    println!("consumer_ref\t{consumer_ref}");
    println!("proposition_ref\t{proposition_ref}");
    println!("source_revision_ref\t{source_revision_ref}");
    println!("statement_digest\t{statement_digest}");
    println!("statement_language\treviewed-pnf");
    println!("target_prover\tagda");
    println!("requested_result_kind\tformal-proof");
    println!("da51_address\t{}", da51_address.as_deref().unwrap_or("-"));
    println!("route_query\t{}", sanitize(&query));
    println!("obligation_kind_ref\t{obligation_kind_ref}");
    println!("required_by\t{}", sanitize(&required_by));
    Ok(())
}
