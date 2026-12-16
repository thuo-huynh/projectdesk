//! Writes the sample project's linked workbook, as the app would: `cargo run -p projectdesk-core --example export_sample -- out.xlsx`.

fn main() -> projectdesk_core::Result<()> {
    let path = std::env::args().nth(1).unwrap_or_else(|| "MobileBanking-ABC.xlsx".into());
    let mut store = projectdesk_core::Store::open_in_memory()?;
    store.set_today("2026-12-16")?;
    store.seed_sample_if_empty()?;
    let project_id = store.projects()?[0].id.clone();
    store.create_linked_workbook(&project_id, &path)?;
    println!("wrote {path}");
    Ok(())
}
