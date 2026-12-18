//! Parse a device file, a family and a listing.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::catalog::{Device, Family};
use super::error::{Error, Result};
use super::geometry::Geometry;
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
#[serde(deny_unknown_fields)]
pub struct ListedModel {
    /// The SKU.
    pub sku: String,
    /// The model name that the source gives.
    pub name: String,
    /// The product category that the source gives, for example `LED Bulbs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListingFile {
    schema_version: u32,
    #[serde(default, rename = "requires")]
    _requires: Option<crate::codec::Requires>,
    listing: String,
    source: String,
    models: Vec<ModelRow>,
    device: serde_norway::Mapping,
}

/// A [`ListedModel`] as the file states it. A listing file refuses an unknown
/// field, and the public type accepts one, as the 1.x promise requires.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelRow {
    sku: String,
    name: String,
    #[serde(default)]
    category: Option<String>,
    /// The lit length that the source gives in the model name. It becomes
    /// the `geometry` of the model.
    #[serde(default)]
    length_m: Option<f64>,
}

impl ModelRow {
    fn geometry(&self, file: &str) -> Result<Option<Geometry>> {
        let Some(length_m) = self.length_m else {
            return Ok(None);
        };
        Geometry::line(length_m).map(Some).map_err(|reason| {
            let reason = format!("model `{}`: {reason}", self.sku);
            device_file(
                file,
                <serde_norway::Error as serde::de::Error>::custom(reason),
            )
        })
    }
}

impl From<ModelRow> for ListedModel {
    fn from(row: ModelRow) -> Self {
        Self {
            sku: row.sku,
            name: row.name,
            category: row.category,
        }
    }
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
            .listings
            .iter()
            .flat_map(|listing| &listing.models)
            .find(|model| model.sku.eq_ignore_ascii_case(sku))
            .and_then(|model| model.category.as_deref())
    }
}

impl Catalog {
    pub(super) fn build<'a, 'b, 'c>(
        mut inner: Inner,
        sources: impl IntoIterator<Item = (&'a str, &'a str)>,
        families: impl IntoIterator<Item = (&'b str, &'b str)>,
        listings: impl IntoIterator<Item = (&'c str, &'c str)>,
    ) -> Result<Self> {
        for (file, yaml) in families {
            let family = parse_family(file, yaml)?;
            inner.families.insert(family.family.clone(), family);
        }
        for (file, yaml) in sources {
            let device = inner.parse_device(file, yaml)?;
            inner.push(device, file)?;
        }
        inner.load_listings(listings)?;
        Ok(Self(std::sync::Arc::new(inner)))
    }
}

impl Inner {
    /// Every listing first, then each file that adds to listed models.
    pub(super) fn load_listings<'a>(
        &mut self,
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<()> {
        let mut draws = Vec::new();
        let mut bodies = BTreeMap::new();
        for (file, yaml) in files {
            if super::listed_draw::is_draw(yaml) {
                draws.push((file, yaml));
                continue;
            }
            let (listing, devices, body) = self.parse_listing(file, yaml)?;
            for device in devices {
                self.push(device, file)?;
            }
            bodies.insert(listing.listing.clone(), body);
            self.listings.push(listing);
        }
        for (file, yaml) in draws {
            self.apply_draws(file, yaml, &bodies)?;
        }
        Ok(())
    }

    /// Call after every device file: a SKU that one claims is skipped.
    /// Also returns the body of the shared definition, for `draw.yaml`.
    pub(super) fn parse_listing(
        &self,
        file: &str,
        yaml: &str,
    ) -> Result<(Listing, Vec<Device>, serde_norway::Mapping)> {
        let yaml = self.source(file, yaml)?;
        let parsed: ListingFile =
            serde_norway::from_str(&yaml).map_err(|e| device_file(file, e))?;
        check_version(file, parsed.schema_version)?;

        let mut body = parsed.device;
        body.insert("schema_version".into(), SCHEMA_VERSION.into());
        body.insert("sku".into(), "".into());
        body.insert("name".into(), "".into());
        let text = serde_norway::to_string(&body).map_err(|e| device_file(file, e))?;
        let template = self.parse_device(file, &text)?;

        let claimed = |sku: &str| {
            self.index
                .get(&sku.to_uppercase())
                .and_then(|at| self.devices.get(*at))
                .is_some_and(|device| device.listing.is_none())
        };
        let mut devices = Vec::new();
        for model in parsed.models.iter().filter(|model| !claimed(&model.sku)) {
            let mut device = template.clone();
            device.sku.clone_from(&model.sku);
            device.name.clone_from(&model.name);
            device.listing = Some(parsed.listing.clone());
            device.category.clone_from(&model.category);
            if let Some(geometry) = model.geometry(file)? {
                device.geometry = Some(geometry);
            }
            devices.push(device);
        }
        let listing = Listing {
            listing: parsed.listing,
            source: parsed.source,
            models: parsed.models.into_iter().map(ListedModel::from).collect(),
            device: template,
        };
        Ok((listing, devices, body))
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

pub(super) fn device_file(file: &str, source: serde_norway::Error) -> Error {
    Error::DeviceFile {
        file: file.to_owned(),
        source: Box::new(source),
    }
}

pub(super) fn check_version(file: &str, found: u32) -> Result<()> {
    if found == SCHEMA_VERSION {
        return Ok(());
    }
    Err(Error::SchemaVersion {
        file: file.to_owned(),
        found,
        supported: SCHEMA_VERSION,
    })
}
