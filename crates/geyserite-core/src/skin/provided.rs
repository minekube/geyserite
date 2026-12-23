//! Provided default skins
//!
//! Ported from: org/geysermc/geyser/skin/ProvidedSkins.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/skin/ProvidedSkins.java
//!
//! Handles default player skins when no custom skin is available.

use uuid::Uuid;

use super::types::Skin;

/// Default skin names from Minecraft
const SKIN_NAMES: &[&str] = &[
    "alex", "ari", "efe", "kai", "makena", "noor", "steve", "sunny", "zuri"
];

/// A provided default skin
#[derive(Debug, Clone)]
pub struct ProvidedSkin {
    /// The skin data
    pub skin: Skin,
    /// Whether this is a slim (Alex) model
    pub is_slim: bool,
}

impl ProvidedSkin {
    /// Create a new provided skin
    pub fn new(name: &str, is_slim: bool) -> Self {
        // Generate a default skin identifier based on name and model type
        // In production, this would load from actual skin assets
        let identifier = format!("geysermc:{}_{}", name, if is_slim { "slim" } else { "wide" });
        
        // Generate a default skin pattern (64x64 RGBA)
        // This creates a simple colored pattern based on the skin name
        let color = name_to_color(name);
        let skin_data = generate_default_skin_data(color);
        
        Self {
            skin: Skin::with_failed(identifier, skin_data, true),
            is_slim,
        }
    }
}

/// Convert a skin name to a color value
fn name_to_color(name: &str) -> u32 {
    match name {
        "alex" => 0xFF8B4513,   // Saddle brown
        "ari" => 0xFF9932CC,    // Dark orchid
        "efe" => 0xFF228B22,    // Forest green
        "kai" => 0xFF4169E1,    // Royal blue
        "makena" => 0xFFDC143C, // Crimson
        "noor" => 0xFFFFD700,   // Gold
        "steve" => 0xFF1E90FF,  // Dodger blue
        "sunny" => 0xFFFFA500,  // Orange
        "zuri" => 0xFF9370DB,   // Medium purple
        _ => 0xFF808080,        // Gray fallback
    }
}

/// Generate a simple default skin pattern
fn generate_default_skin_data(base_color: u32) -> Vec<u8> {
    let mut data = Vec::with_capacity(64 * 64 * 4);
    
    // Extract color components
    let r = ((base_color >> 16) & 0xFF) as u8;
    let g = ((base_color >> 8) & 0xFF) as u8;
    let b = (base_color & 0xFF) as u8;
    let a = ((base_color >> 24) & 0xFF) as u8;
    
    // Generate a simple skin pattern
    for y in 0..64 {
        for x in 0..64 {
            // Create some variation based on position
            let variation = ((x + y) % 8) as i16;
            let r_var = (r as i16 + variation * 2).clamp(0, 255) as u8;
            let g_var = (g as i16 + variation * 2).clamp(0, 255) as u8;
            let b_var = (b as i16 + variation * 2).clamp(0, 255) as u8;
            
            // Head area is brighter
            let (r_final, g_final, b_final) = if y < 16 && x < 32 {
                (r_var.saturating_add(20), g_var.saturating_add(20), b_var.saturating_add(20))
            } else {
                (r_var, g_var, b_var)
            };
            
            data.push(r_final);
            data.push(g_final);
            data.push(b_final);
            data.push(a);
        }
    }
    
    data
}

/// Provided skins manager
pub struct ProvidedSkins;

impl ProvidedSkins {
    /// Get a default skin for a player UUID
    ///
    /// Selects from available default skins based on UUID hash,
    /// ensuring consistent skin assignment for the same UUID.
    pub fn get_default_skin(uuid: Uuid) -> ProvidedSkin {
        // Java's `Math.floorMod(uuid.hashCode(), 18)`: 9 slim skins, then 9 wide ones
        let (high, low) = uuid.as_u64_pair();
        let bits = high ^ low;
        let hash = (bits >> 32) as i32 ^ bits as i32;
        let index = hash.rem_euclid(SKIN_NAMES.len() as i32 * 2) as usize;
        
        let is_slim = index < SKIN_NAMES.len();
        let name_index = index % SKIN_NAMES.len();
        let name = SKIN_NAMES[name_index];
        
        ProvidedSkin::new(name, is_slim)
    }
    
    /// Get a specific named skin
    pub fn get_skin_by_name(name: &str, is_slim: bool) -> ProvidedSkin {
        ProvidedSkin::new(name, is_slim)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_get_default_skin() {
        let uuid1 = Uuid::parse_str("12345678-1234-1234-1234-123456789012").unwrap();
        let skin1 = ProvidedSkins::get_default_skin(uuid1);
        
        // Same UUID should get same skin
        let skin1_again = ProvidedSkins::get_default_skin(uuid1);
        assert_eq!(skin1.is_slim, skin1_again.is_slim);
        
        // Different UUID might get different skin
        let uuid2 = Uuid::parse_str("87654321-4321-4321-4321-210987654321").unwrap();
        let skin2 = ProvidedSkins::get_default_skin(uuid2);
        // Just verify it works, may or may not be different
        assert!(skin2.skin.skin_data().len() > 0);
    }
    
    #[test]
    fn test_skin_data_size() {
        let skin = ProvidedSkins::get_default_skin(Uuid::nil());
        // 64x64 RGBA = 16384 bytes
        assert_eq!(skin.skin.skin_data().len(), 64 * 64 * 4);
    }
    
    #[test]
    fn test_get_skin_by_name() {
        let steve_wide = ProvidedSkins::get_skin_by_name("steve", false);
        assert!(!steve_wide.is_slim);
        assert!(steve_wide.skin.texture_url().contains("steve"));
        
        let alex_slim = ProvidedSkins::get_skin_by_name("alex", true);
        assert!(alex_slim.is_slim);
        assert!(alex_slim.skin.texture_url().contains("alex"));
    }
}
