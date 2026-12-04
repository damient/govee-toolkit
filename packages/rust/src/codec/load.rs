//! Parse a device file, a family and a listing.

use serde::{Deserialize, Serialize};

use super::catalog::{Device, Family};
use super::error::{Error, Result};
use super::{Catalog, Inner, SCHEMA_VERSION};

/// One `devices/listed/*.yaml` file: unverified models and their definition.
#[derive(Debug, Clone, Serialize)]
pub struct Listing {
    /// The name every model of the list carries in [`Device::listing`].
    pub listing: String,
    /// Where the list of models comes from, as a repository path.
    pub source: String,
    /// Every model of the file, one that a device file claims included.
    pub models: Vec<ListedModel>,
    /// The shared definition, with an empty `sku` and `name`.
    pub device: Device,
}

/// One model of a [`Listing`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct ListedModel {
    /// The SKU.
    pub sku: String,
    /// The model name that the source gives.
    pub name: String,
    /// The product category that the source gives, for example `LED Bulbs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
}

/// A listing, its models as devices, and the uppercased SKU and category of
/// each model that has one.
type ParsedListing = (Listing, Vec<Device>, Vec<(String, String)>);

#[derive(Deserialize)]
struct ListingFile {
    schema_version: u32,
    listing: String,
    source: String,
    models: Vec<ModelRow>,
    device: serde_norway::Mapping,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelRow {
    sku: String,
    name: String,
    #[serde(default)]
    category: Option<String>,
}

impl Catalog {
    /// Every model of a listing that resolves, as its [`Device`].
    pub fn listed(&self) -> impl Iterator<Item = &Device> {
        self.0.devices.iter().filter(|device| {
            device.listing.is_some()
                && self
                    .device(&device.sku)
                    .is_ok_and(|found| std::ptr::eq(found, *device))
        })
    }

    /// The listings the catalog was built with, every model included.
    #[must_use]
    pub fn listings(&self) -> &[Listing] {
        &self.0.listings
    }

    /// The category that the source of a listing gives the model, such as
    /// `Ceiling Light`. `None` for a model that no listing names.
    #[must_use]
    pub fn category(&self, sku: &str) -> Option<&str> {
        self.0
            .categories
            .get(&sku.to_uppercase())
            .map(String::as_str)
    }
}

impl Inner {
    /// Call after every device file: a SKU that one claims is skipped.
    pub(super) fn parse_listing(&self, file: &str, yaml: &str) -> Result<ParsedListing> {
        let parsed: ListingFile = serde_norway::from_str(yaml).map_err(|e| device_file(file, e))?;
        check_version(file, parsed.schema_version)?;

        let mut body = parsed.device;
        body.insert("schema_version".into(), SCHEMA_VERSION.into());
        body.insert("sku".into(), "".into());
        body.insert("name".into(), "".into());
        let body = serde_norway::to_string(&body).map_err(|e| device_file(file, e))?;
        let template = self.parse_device(file, &body)?;

        let claimed = |sku: &str| {
            self.index
                .get(&sku.to_uppercase())
                .and_then(|at| self.devices.get(*at))
                .is_some_and(|device| device.listing.is_none())
        };
        let devices = parsed
            .models
            .iter()
            .filter(|model| !claimed(&model.sku))
            .map(|model| {
                let mut device = template.clone();
                device.sku.clone_from(&model.sku);
                device.name.clone_from(&model.name);
                device.listing = Some(parsed.listing.clone());
                device.category.clone_from(&model.category);
                device
            })
            .collect();
        let categories = parsed
            .models
            .iter()
            .filter_map(|model| Some((model.sku.to_uppercase(), model.category.clone()?)))
            .collect();
        let listing = Listing {
            listing: parsed.listing,
            source: parsed.source,
            models: parsed
                .models
                .into_iter()
                .map(|model| ListedModel {
                    sku: model.sku,
                    name: model.name,
                    category: model.category,
                })
                .collect(),
            device: template,
        };
        Ok((listing, devices, categories))
    }
}

pub(super) fn parse(file: &str, yaml: &str) -> Result<Device> {
    let device: Device = serde_norway::from_str(yaml).map_err(|e| device_file(file, e))?;
    check_version(file, device.schema_version)?;
    Ok(device)
}

pub(super) fn parse_family(file: &str, yaml: &str) -> Result<Family> {
    let family: Family = serde_norway::from_str(yaml).map_err(|e| device_file(file, e))?;
    check_version(file, family.schema_version)?;
    Ok(family)
}

fn device_file(file: &str, source: serde_norway::Error) -> Error {
    Error::DeviceFile {
        file: file.to_owned(),
        source: Box::new(source),
    }
}

fn check_version(file: &str, found: u32) -> Result<()> {
    if found == SCHEMA_VERSION {
        return Ok(());
    }
    Err(Error::SchemaVersion {
        file: file.to_owned(),
        found,
        supported: SCHEMA_VERSION,
    })
}
