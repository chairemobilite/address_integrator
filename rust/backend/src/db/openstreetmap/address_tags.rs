//! Add to OSM the missing `addr:postcode`, `addr:city`, `addr:suburb` (their former municipality) and `addr:borough`
//! of the OSM addresses matched to combined addresses: the user confirms them, they are sent in one changeset (see
//! `osm_changeset`), then saved in the OSM addresses table.
//! A tag already in OSM is never replaced. `addr:housenumber` and `addr:street` tell whether the OSM address is the
//! right one: they are never changed, and an element whose ones are no longer those of the table is left out.

use anyhow::{bail, ensure, Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use shared::utils::format_postal_code_with_space;
use std::collections::{BTreeMap, HashMap, HashSet};

use super::connection::get_full_addresses_table;
use super::osm_authorization::get_access_token;
use super::osm_changeset::{fetch_elements, get_api_url, upload_elements, Element};
use crate::cli::osm::address_records::AddressElement;
use crate::cli::osm::addresses_import::element_records;
use crate::db::combined::address_decisions::{unchanged_forced_osm, update_forced_osm_versions};
use crate::db::get_shared_pool;

/// Comment of the changesets adding address tags
const COMMENT: &str = "#ChaireMobilite add missing addr:postcode and addr:city";
/// Comment of those adding `addr:suburb`
const COMMENT_WITH_SUBURB: &str =
    "#ChaireMobilite add missing addr:postcode, addr:city and addr:suburb";
/// Comment of those adding `addr:borough`
const COMMENT_WITH_BOROUGH: &str =
    "#ChaireMobilite add missing addr:postcode, addr:city and addr:borough";

/// Types of the OSM elements, see `fetch_elements`
const ELEMENT_TYPES: [&str; 3] = ["node", "way", "relation"];

/// Missing address tags to add to an OSM element
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingAddressTags {
    /// Type and id of the element, e.g. `node/12`
    pub osm_id: String,
    /// `addr:postcode` to add, `None` when it is not missing
    pub postcode: Option<String>,
    /// `addr:city` to add, `None` when it is not missing
    pub city: Option<String>,
    /// `addr:suburb` to add, `None` when it is not missing
    pub suburb: Option<String>,
    /// `addr:borough` to add, `None` when it is not missing
    pub borough: Option<String>,
}

/// Why the tags of an element are not added
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SkippedReason {
    /// Deleted in OSM since its last download
    Deleted,
    /// Its `addr:housenumber` or `addr:street` in OSM is no longer the one of the OSM addresses table
    AddressChanged,
    /// It now has another `addr:postcode`, `addr:city`, `addr:suburb` or `addr:borough` in OSM: to correct by hand
    OtherValue,
}

/// Element whose tags are not added
#[derive(Debug, PartialEq, Serialize)]
pub struct SkippedElement {
    pub osm_id: String,
    pub reason: SkippedReason,
}

/// Result of `add_missing_address_tags`
#[derive(Debug, Serialize)]
pub struct AddedAddressTags {
    /// Id of the changeset, `None` when there was nothing to send
    pub changeset_id: Option<i64>,
    /// Number of elements sent
    pub added: usize,
    pub skipped: Vec<SkippedElement>,
}

/// Housenumbers of an OSM address, each with its street, as in the OSM addresses table
type Housenumbers = HashSet<(Option<String>, Option<String>)>;

/// Housenumbers of the tags of an element, as the download stores them (see `element_records`)
pub(super) fn tag_housenumbers(tags: &BTreeMap<String, String>) -> Housenumbers {
    let tags = tags
        .iter()
        .map(|(key, value)| (key.clone(), value.clone().into()))
        .collect();
    // Only the housenumbers and street of the records are read, not their point nor their id
    let element = AddressElement {
        element_type: "node",
        id: 0,
        lat: 0.0,
        lon: 0.0,
        tags: &tags,
    };
    let (records, _mismatch) = element_records(&element, None);
    records
        .into_iter()
        .map(|record| (record.housenumber, record.street))
        .collect()
}

/// Value of a tag, `None` when missing or empty
fn tag<'a>(element: &'a Element, key: &str) -> Option<&'a str> {
    let value = element.tags().get(key).map(String::as_str);
    value.filter(|value| !value.trim().is_empty())
}

/// The element with the missing tags added, `None` when it already has them in OSM, e.g. added since its last
/// download; the reason when they are not to add. No tag with a value is changed.
///
/// * `element` - Element as it is now in OSM
/// * `missing` - Tags to add
/// * `stored` - Housenumbers of the element in the OSM addresses table
fn with_missing_tags(
    mut element: Element,
    missing: &MissingAddressTags,
    stored: &Housenumbers,
) -> Result<Option<Element>, SkippedReason> {
    if tag_housenumbers(element.tags()) != *stored {
        return Err(SkippedReason::AddressChanged);
    }
    let is_other = |key: &str, added: &Option<String>, normalize: fn(&str) -> String| {
        tag(&element, key)
            .zip(added.as_deref())
            .is_some_and(|(current, added)| normalize(current) != normalize(added))
    };
    if is_other(
        "addr:postcode",
        &missing.postcode,
        format_postal_code_with_space,
    ) || is_other("addr:city", &missing.city, str::to_string)
        || is_other("addr:suburb", &missing.suburb, str::to_string)
        || is_other("addr:borough", &missing.borough, str::to_string)
    {
        return Err(SkippedReason::OtherValue);
    }
    let mut is_changed = false;
    for (key, added) in [
        ("addr:postcode", &missing.postcode),
        ("addr:city", &missing.city),
        ("addr:suburb", &missing.suburb),
        ("addr:borough", &missing.borough),
    ] {
        if let Some(added) = added.as_ref().filter(|_| tag(&element, key).is_none()) {
            element.tags_mut().insert(key.to_string(), added.clone());
            is_changed = true;
        }
    }
    Ok(is_changed.then_some(element))
}

/// Housenumbers of the elements in the OSM addresses table, by `osm_id`
async fn stored_housenumbers(osm_ids: &[&str]) -> Result<HashMap<String, Housenumbers>> {
    let rows: Vec<(String, Option<String>, Option<String>)> = sqlx::query_as(&format!(
        "SELECT osm_id, housenumber, street FROM {} WHERE osm_id IN (SELECT unnest($1::text[]))",
        get_full_addresses_table()
    ))
    .bind(osm_ids)
    .fetch_all(&get_shared_pool().await)
    .await?;
    let mut stored: HashMap<String, Housenumbers> = HashMap::new();
    for (osm_id, housenumber, street) in rows {
        stored
            .entry(osm_id)
            .or_default()
            .insert((housenumber, street));
    }
    Ok(stored)
}

/// Save the `addr:postcode`, `addr:city`, `addr:suburb` and `addr:borough` of the elements in the OSM addresses table
pub async fn save_address_tags(elements: &[Element]) -> Result<()> {
    let osm_ids: Vec<String> = elements.iter().map(Element::osm_id).collect();
    let values = |key: &str| -> Vec<Option<&str>> {
        elements.iter().map(|element| tag(element, key)).collect()
    };
    sqlx::query(&format!(
        "UPDATE {} a SET postcode = t.postcode, city = t.city, suburb = t.suburb, borough = t.borough \
         FROM unnest($1::text[], $2::text[], $3::text[], $4::text[], $5::text[]) \
             AS t(osm_id, postcode, city, suburb, borough) \
         WHERE a.osm_id = t.osm_id",
        get_full_addresses_table()
    ))
    .bind(&osm_ids)
    .bind(values("addr:postcode"))
    .bind(values("addr:city"))
    .bind(values("addr:suburb"))
    .bind(values("addr:borough"))
    .execute(&get_shared_pool().await)
    .await?;
    Ok(())
}

/// Save the `addr:postcode`, `addr:city`, `addr:suburb` and `addr:borough` of the elements once missing ones were added
/// to them, those accepted as they are by hand staying accepted (see `AddressAction::ForceOsm`)
pub async fn save_added_address_tags(elements: &[Element]) -> Result<()> {
    let osm_ids: Vec<String> = elements.iter().map(Element::osm_id).collect();
    let forced = unchanged_forced_osm(&osm_ids).await?;
    save_address_tags(elements).await?;
    update_forced_osm_versions(&forced).await
}

/// Elements of the ids as they are now in OSM, by `osm_id`, without the deleted ones
async fn read_elements(
    client: &Client,
    api_url: &str,
    osm_ids: &[&str],
) -> Result<HashMap<String, Element>> {
    let mut ids: HashMap<&str, Vec<i64>> = HashMap::new();
    for osm_id in osm_ids {
        let (element_type, id) = osm_id
            .split_once('/')
            .filter(|(element_type, _)| ELEMENT_TYPES.contains(element_type))
            .with_context(|| format!("Invalid OSM id `{osm_id}`"))?;
        let id = id
            .parse()
            .with_context(|| format!("Invalid OSM id `{osm_id}`"))?;
        ids.entry(element_type).or_default().push(id);
    }
    let mut elements = HashMap::new();
    for (element_type, ids) in ids {
        for element in fetch_elements(client, api_url, element_type, &ids).await? {
            elements.insert(element.osm_id(), element);
        }
    }
    Ok(elements)
}

/// Tags of the changeset adding the tags: the limits of the former municipalities and of the boroughs have their own
/// source (see backend/src/db/quebecMunicipalities/README.md). A municipality has the ones or the others.
fn changeset_tags(missing: &[MissingAddressTags]) -> [(&'static str, &'static str); 2] {
    let (comment, source) = if missing.iter().any(|tags| tags.suburb.is_some()) {
        (
            COMMENT_WITH_SUBURB,
            "RQA;Données Québec (limites des anciennes municipalités)",
        )
    } else if missing.iter().any(|tags| tags.borough.is_some()) {
        (COMMENT_WITH_BOROUGH, "RQA;MRNF (découpages administratifs)")
    } else {
        (COMMENT, "RQA")
    };
    [("comment", comment), ("source", source)]
}

/// Add the missing tags to their OSM elements, in one changeset. Each element is read again in OSM first: the tags it
/// has since its last download are kept, and it is left out for a `SkippedReason`. The `addr:postcode`, `addr:city`,
/// `addr:suburb` and `addr:borough` of the elements in OSM are then saved in the OSM addresses table, those found
/// with another value included, for the address validation to show them as differences. Nothing is saved when the API
/// refuses the changeset, e.g. for an element changed while it is sent.
///
/// * `missing` - Tags to add, once per element
pub async fn add_missing_address_tags(missing: &[MissingAddressTags]) -> Result<AddedAddressTags> {
    let Some(access_token) = get_access_token()? else {
        bail!("OSM edits are not authorized yet");
    };
    let osm_ids: Vec<&str> = missing.iter().map(|tags| tags.osm_id.as_str()).collect();
    ensure!(!osm_ids.is_empty(), "No address tag to add");
    ensure!(
        osm_ids.iter().collect::<HashSet<_>>().len() == osm_ids.len(),
        "An OSM element is given more than once"
    );
    let (client, api_url) = (Client::new(), get_api_url());
    let stored = stored_housenumbers(&osm_ids).await?;
    let mut in_osm = read_elements(&client, &api_url, &osm_ids).await?;
    let (mut to_send, mut read, mut skipped) = (Vec::new(), Vec::new(), Vec::new());
    for tags in missing {
        let result = match in_osm.remove(&tags.osm_id) {
            None => Err(SkippedReason::Deleted),
            Some(element) => {
                let stored = stored.get(&tags.osm_id).cloned().unwrap_or_default();
                let result = with_missing_tags(element.clone(), tags, &stored);
                if matches!(result, Ok(_) | Err(SkippedReason::OtherValue)) {
                    read.push(element);
                }
                result
            }
        };
        match result {
            Ok(element) => to_send.extend(element),
            Err(reason) => skipped.push(SkippedElement {
                osm_id: tags.osm_id.clone(),
                reason,
            }),
        }
    }
    let changeset_id = if to_send.is_empty() {
        None
    } else {
        let changeset_tags = changeset_tags(missing);
        Some(upload_elements(&client, &api_url, &access_token, &changeset_tags, &to_send).await?)
    };
    let added = to_send.len();
    // First as they were in OSM: one changed there since it was accepted as it is by hand is no longer accepted
    save_address_tags(&read).await?;
    save_added_address_tags(&to_send).await?;
    Ok(AddedAddressTags {
        changeset_id,
        added,
        skipped,
    })
}

#[cfg(test)]
mod tests {
    use super::super::osm_changeset::Node;
    use super::*;

    /// Tags of an element
    type Tags<'a> = &'a [(&'a str, &'a str)];

    fn node(tags: Tags) -> Element {
        Element::Node(Node {
            id: 12,
            version: 3,
            lat: 47.5,
            lon: -61.5,
            tags: tags
                .iter()
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect(),
        })
    }

    #[test]
    fn test_with_missing_tags() {
        const HOUSENUMBER: (&str, &str) = ("addr:housenumber", "10;12");
        const STREET: (&str, &str) = ("addr:street", "Rue A");
        const POSTCODE: (&str, &str) = ("addr:postcode", "G4T 1A1");
        const CITY: (&str, &str) = ("addr:city", "Fatima");
        const SUBURB: (&str, &str) = ("addr:suburb", "Chomedey");
        const BOROUGH: (&str, &str) = ("addr:borough", "Lachine");
        const SHOP: (&str, &str) = ("shop", "yes");
        let stored: Housenumbers = ["10", "12"]
            .map(|housenumber| (Some(housenumber.to_string()), Some("Rue A".to_string())))
            .into();
        let (postcode, city) = (Some(POSTCODE.1), Some(CITY.1));
        let (suburb, borough) = (Some(SUBURB.1), Some(BOROUGH.1));
        // (description, tags in OSM, postcode, city, suburb and borough to add, expected tags: none when nothing is
        // missing)
        type Case<'a> = (
            &'a str,
            Tags<'a>,
            [Option<&'a str>; 4],
            Result<Option<Tags<'a>>, SkippedReason>,
        );
        let cases: [Case; 18] = [
            (
                "both missing, the other tags kept",
                &[HOUSENUMBER, STREET, SHOP],
                [postcode, city, None, None],
                Ok(Some(&[HOUSENUMBER, STREET, SHOP, POSTCODE, CITY])),
            ),
            (
                "postcode missing",
                &[HOUSENUMBER, STREET, CITY],
                [postcode, None, None, None],
                Ok(Some(&[HOUSENUMBER, STREET, CITY, POSTCODE])),
            ),
            (
                "city missing",
                &[HOUSENUMBER, STREET, POSTCODE],
                [None, city, None, None],
                Ok(Some(&[HOUSENUMBER, STREET, POSTCODE, CITY])),
            ),
            (
                "empty tag",
                &[HOUSENUMBER, STREET, POSTCODE, ("addr:city", "")],
                [None, city, None, None],
                Ok(Some(&[HOUSENUMBER, STREET, POSTCODE, CITY])),
            ),
            (
                "city added in OSM since",
                &[HOUSENUMBER, STREET, CITY],
                [postcode, city, None, None],
                Ok(Some(&[HOUSENUMBER, STREET, CITY, POSTCODE])),
            ),
            (
                "both added in OSM since",
                &[HOUSENUMBER, STREET, POSTCODE, CITY],
                [postcode, city, None, None],
                Ok(None),
            ),
            (
                "same postcode written without space",
                &[HOUSENUMBER, STREET, ("addr:postcode", "g4t1a1")],
                [postcode, None, None, None],
                Ok(None),
            ),
            (
                "nothing to add",
                &[HOUSENUMBER, STREET],
                [None, None, None, None],
                Ok(None),
            ),
            (
                "another postcode in OSM",
                &[HOUSENUMBER, STREET, ("addr:postcode", "G4T 9Z9")],
                [postcode, city, None, None],
                Err(SkippedReason::OtherValue),
            ),
            (
                "another city in OSM",
                &[HOUSENUMBER, STREET, ("addr:city", "L'Étang-du-Nord")],
                [postcode, city, None, None],
                Err(SkippedReason::OtherValue),
            ),
            (
                "all missing",
                &[HOUSENUMBER, STREET],
                [postcode, city, suburb, None],
                Ok(Some(&[HOUSENUMBER, STREET, POSTCODE, CITY, SUBURB])),
            ),
            (
                "suburb missing",
                &[HOUSENUMBER, STREET, POSTCODE, CITY],
                [None, None, suburb, None],
                Ok(Some(&[HOUSENUMBER, STREET, POSTCODE, CITY, SUBURB])),
            ),
            (
                "another suburb in OSM",
                &[HOUSENUMBER, STREET, ("addr:suburb", "Pont-Viau")],
                [postcode, city, suburb, None],
                Err(SkippedReason::OtherValue),
            ),
            (
                "borough missing",
                &[HOUSENUMBER, STREET, POSTCODE, CITY],
                [None, None, None, borough],
                Ok(Some(&[HOUSENUMBER, STREET, POSTCODE, CITY, BOROUGH])),
            ),
            (
                "another borough in OSM",
                &[HOUSENUMBER, STREET, ("addr:borough", "Verdun")],
                [postcode, city, None, borough],
                Err(SkippedReason::OtherValue),
            ),
            (
                "another housenumber in OSM",
                &[("addr:housenumber", "10"), STREET],
                [postcode, city, None, None],
                Err(SkippedReason::AddressChanged),
            ),
            (
                "another street in OSM",
                &[HOUSENUMBER, ("addr:street", "Rue B")],
                [postcode, city, None, None],
                Err(SkippedReason::AddressChanged),
            ),
            (
                "no longer an address in OSM",
                &[SHOP],
                [postcode, city, None, None],
                Err(SkippedReason::AddressChanged),
            ),
        ];
        for (description, tags, [postcode, city, suburb, borough], expected) in cases {
            let missing = MissingAddressTags {
                osm_id: "node/12".to_string(),
                postcode: postcode.map(str::to_string),
                city: city.map(str::to_string),
                suburb: suburb.map(str::to_string),
                borough: borough.map(str::to_string),
            };
            assert_eq!(
                with_missing_tags(node(tags), &missing, &stored),
                expected.map(|tags| tags.map(node)),
                "{description}"
            );
        }
    }

    #[test]
    fn test_changeset_tags() {
        let tags = |suburb: Option<&str>, borough: Option<&str>| MissingAddressTags {
            osm_id: "node/12".to_string(),
            postcode: None,
            city: Some("Laval".to_string()),
            suburb: suburb.map(str::to_string),
            borough: borough.map(str::to_string),
        };
        // (description, tags to add to the second element, expected comment and source)
        let cases = [
            (
                "without suburb nor borough",
                tags(None, None),
                "#ChaireMobilite add missing addr:postcode and addr:city",
                "RQA",
            ),
            (
                "with a suburb",
                tags(Some("Chomedey"), None),
                "#ChaireMobilite add missing addr:postcode, addr:city and addr:suburb",
                "RQA;Données Québec (limites des anciennes municipalités)",
            ),
            (
                "with a borough",
                tags(None, Some("Lachine")),
                "#ChaireMobilite add missing addr:postcode, addr:city and addr:borough",
                "RQA;MRNF (découpages administratifs)",
            ),
        ];
        for (description, second, comment, source) in cases {
            assert_eq!(
                changeset_tags(&[tags(None, None), second]),
                [("comment", comment), ("source", source)],
                "{description}"
            );
        }
    }

    #[tokio::test]
    async fn test_read_elements_invalid_id() {
        for osm_id in ["12", "node/", "node/a", "changeset/12"] {
            let result = read_elements(&Client::new(), "", &[osm_id]).await;
            assert!(result.is_err(), "{osm_id}");
        }
    }
}
