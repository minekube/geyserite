//! Custom mappings config reader
//!
//! Ported from: org/geysermc/geyser/registry/mappings/MappingsConfigReader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/MappingsConfigReader.java

use crate::registry::mappings::versions::MappingsReader;
use crate::registry::mappings::versions::MappingsReaderV1;
use crate::registry::mappings::util::CustomBlockMapping;
use crate::GeyserImpl;
use geyserite_api::item::custom::CustomItemData;
use serde_json::Value as JsonValue;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Reads custom mapping configurations from JSON files
pub struct MappingsConfigReader {
    mapping_readers: HashMap<i32, Box<dyn MappingsReader>>,
    custom_mappings_directory: PathBuf,
}

impl MappingsConfigReader {
    /// Creates a new mappings config reader
    pub fn new() -> Self {
        let mut mapping_readers: HashMap<i32, Box<dyn MappingsReader>> = HashMap::new();
        mapping_readers.insert(1, Box::new(MappingsReaderV1::new()));

        Self {
            mapping_readers,
            custom_mappings_directory: GeyserImpl::instance()
                .bootstrap()
                .config_folder()
                .join("custom_mappings"),
        }
    }

    /// Gets all custom mapping JSON files
    ///
    /// # Returns
    /// Array of paths to JSON mapping files
    pub fn get_custom_mappings_files(&self) -> Vec<PathBuf> {
        match fs::read_dir(&self.custom_mappings_directory) {
            Ok(entries) => entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension()
                        .map(|ext| ext == "json")
                        .unwrap_or(false)
                })
                .collect(),
            Err(_) => Vec::new(),
        }
    }

    /// Ensures the mappings directory exists
    ///
    /// # Arguments
    /// * `mappings_directory` - The directory to check/create
    ///
    /// # Returns
    /// True if directory exists or was created successfully
    pub fn ensure_mappings_directory(&self, mappings_directory: &Path) -> bool {
        if !mappings_directory.exists() {
            match fs::create_dir_all(mappings_directory) {
                Ok(_) => true,
                Err(e) => {
                    GeyserImpl::instance()
                        .logger()
                        .error(&format!("Failed to create mappings directory: {}", e));
                    false
                }
            }
        } else {
            true
        }
    }

    /// Loads item mappings from JSON files
    ///
    /// # Arguments
    /// * `consumer` - Function to call for each mapping (identifier, custom item data)
    pub fn load_item_mappings_from_json<F>(&self, mut consumer: F)
    where
        F: FnMut(&str, Box<dyn CustomItemData>),
    {
        if !self.ensure_mappings_directory(&self.custom_mappings_directory) {
            return;
        }

        let mappings_files = self.get_custom_mappings_files();
        for mappings_file in mappings_files {
            self.read_item_mappings_from_json(&mappings_file, &mut consumer);
        }
    }

    /// Loads block mappings from JSON files
    ///
    /// # Arguments
    /// * `consumer` - Function to call for each mapping (identifier, custom block mapping)
    pub fn load_block_mappings_from_json<F>(&self, mut consumer: F)
    where
        F: FnMut(&str, CustomBlockMapping),
    {
        if !self.ensure_mappings_directory(&self.custom_mappings_directory) {
            return;
        }

        let mappings_files = self.get_custom_mappings_files();
        for mappings_file in mappings_files {
            self.read_block_mappings_from_json(&mappings_file, &mut consumer);
        }
    }

    /// Gets the mappings root JSON object
    ///
    /// # Arguments
    /// * `file` - Path to the JSON file
    ///
    /// # Returns
    /// The root JSON object, or None on error
    pub fn get_mappings_root(&self, file: &Path) -> Option<serde_json::Map<String, JsonValue>> {
        let content = match fs::read_to_string(file) {
            Ok(c) => c,
            Err(e) => {
                GeyserImpl::instance()
                    .logger()
                    .error(&format!("Failed to read custom mapping file {:?}: {}", file, e));
                return None;
            }
        };

        let mappings_root: JsonValue = match serde_json::from_str(&content) {
            Ok(v) => v,
            Err(e) => {
                GeyserImpl::instance()
                    .logger()
                    .error(&format!("Failed to parse custom mapping file {:?}: {}", file, e));
                return None;
            }
        };

        let obj = match mappings_root.as_object() {
            Some(o) => o.clone(),
            None => {
                GeyserImpl::instance()
                    .logger()
                    .error(&format!("Mappings file {:?} root is not an object!", file));
                return None;
            }
        };

        if !obj.contains_key("format_version") {
            GeyserImpl::instance()
                .logger()
                .error(&format!("Mappings file {:?} is missing the format version field!", file));
            return None;
        }

        Some(obj)
    }

    /// Gets the format version from the mappings root
    ///
    /// # Arguments
    /// * `mappings_root` - The root JSON object
    /// * `file` - Path to the file (for error messages)
    ///
    /// # Returns
    /// The format version, or -1 on error
    pub fn get_format_version(&self, mappings_root: &serde_json::Map<String, JsonValue>, file: &Path) -> i32 {
        let format_version = mappings_root
            .get("format_version")
            .and_then(|v| v.as_i64())
            .map(|v| v as i32)
            .unwrap_or(-1);

        if !self.mapping_readers.contains_key(&format_version) {
            GeyserImpl::instance()
                .logger()
                .error(&format!(
                    "Mappings file {:?} has an unknown format version: {}",
                    file, format_version
                ));
            return -1;
        }

        format_version
    }

    /// Reads item mappings from a JSON file
    ///
    /// # Arguments
    /// * `file` - Path to the JSON file
    /// * `consumer` - Function to call for each mapping
    pub fn read_item_mappings_from_json<F>(&self, file: &Path, consumer: &mut F)
    where
        F: FnMut(&str, Box<dyn CustomItemData>),
    {
        let mappings_root = match self.get_mappings_root(file) {
            Some(root) => root,
            None => return,
        };

        let format_version = self.get_format_version(&mappings_root, file);
        if format_version < 0 {
            return;
        }

        let mappings_json = JsonValue::Object(mappings_root);
        if let Some(reader) = self.mapping_readers.get(&format_version) {
            reader.read_item_mappings(file, &mappings_json, consumer);
        }
    }

    /// Reads block mappings from a JSON file
    ///
    /// # Arguments
    /// * `file` - Path to the JSON file
    /// * `consumer` - Function to call for each mapping
    pub fn read_block_mappings_from_json<F>(&self, file: &Path, consumer: &mut F)
    where
        F: FnMut(&str, CustomBlockMapping),
    {
        let mappings_root = match self.get_mappings_root(file) {
            Some(root) => root,
            None => return,
        };

        let format_version = self.get_format_version(&mappings_root, file);
        if format_version < 0 {
            return;
        }

        let mappings_json = JsonValue::Object(mappings_root);
        if let Some(reader) = self.mapping_readers.get(&format_version) {
            reader.read_block_mappings(file, &mappings_json, consumer);
        }
    }
}
