//! Export a small, joinable selection of real data for interactive inspection.
use crate::{
    catalog::{Catalog, Result},
    emit, terminal, workspace,
};
use std::{fs, io};

const TAG: &str = "v0.0.0";
const FES: i64 = 2548885;

/// Follow the actual city-to-region/country/continent links. The selection trims
/// the catalogue for inspection but never substitutes values or invents rows.
pub fn run(preview_release: bool) -> Result<()> {
    let source = workspace::sources();
    let snapshot = fs::read_to_string(source.join("snapshot-date.txt")).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!(
                "Prepare source files and snapshot-date.txt in {}: {error}",
                source.display()
            ),
        )
    })?;
    let snapshot = snapshot.trim();
    crate::validate_snapshot(snapshot)?;
    let locales = ["ar", "en", "es", "fr", "he"].map(str::to_owned);
    let mut catalog = Catalog::read(&source, &locales)?;
    catalog.cities.retain(|city| city.id == FES);
    let city = catalog
        .cities
        .first()
        .ok_or_else(|| io::Error::other("Fès is missing from this GeoNames snapshot"))?;
    catalog
        .regions
        .retain(|region| city.region_id == Some(region.id));
    catalog
        .countries
        .retain(|country| country.code == city.country_code);
    catalog.continents.retain(|continent| {
        catalog
            .countries
            .iter()
            .any(|country| country.continent_code == continent.code)
    });
    catalog
        .languages
        .retain(|language| locales.contains(&language.code));
    let sample = serde_json::to_string_pretty(city)?;
    let out = workspace::allocate("preview")?;
    emit::export(catalog, &source, &out, &locales, snapshot, TAG, None)?;
    let path = out.join(TAG);
    if preview_release {
        terminal::heading("Release preview · real source excerpt (not for publication)");
        let (_, files) = emit::release_files(&path)?;
        for file in &files {
            println!(
                "  • {}",
                file.file_name().unwrap_or_default().to_string_lossy()
            );
        }
        println!("Preview only: no tag or release was published.");
    } else {
        terminal::heading("Real source excerpt · Fès");
        println!("  Source  GeoNames · snapshot {snapshot} · population in inhabitants");
        println!("{sample}");
    }
    println!("  Files   {}", path.display());
    Ok(())
}
