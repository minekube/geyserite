//! The recipes that a player knows
//!
//! Java has an object for every recipe and every player. Nearly all of them are never looked at again
//! after the client got them, so here they stay in the few bytes in which the server sent them, and
//! players who know the same ones share them.
//!
//! Ported from: org/geysermc/geyser/session/GeyserSession.java (`craftingRecipes`, `javaToBedrockRecipeIds`,
//! `smithingRecipes` and `stonecutterRecipes`)

use std::collections::{HashSet, VecDeque};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};

use bytes::{Bytes, BytesMut};
use geyserite_protocol_java::data::{read_item_stack_template, write_item_stack_template};
use geyserite_protocol_java::packets::clientbound::RecipeDisplayData;
use indexmap::IndexSet;
use parking_lot::{Mutex, RwLock};

use super::recipe::{bedrock_recipe_id, FurnaceRecipeType, GeyserSmithingRecipe, GeyserStonecutterData, RecipeData};
use super::recipe_util::RecipeBudget;
use super::SlotDisplay;
use crate::util::interner::{Interned, Interner};

/// How many recipes are kept that were learned from their result. The server makes one for every item
/// that is repaired or dyed. The client still crafts with older ones, because it tells what it takes,
/// and if one is needed again it is learned again.
pub const MAX_LEARNED: usize = 64;

static RECIPES: LazyLock<Interner<StoredRecipe>> = LazyLock::new(Interner::default);
static PAGES: LazyLock<Interner<Entries>> = LazyLock::new(Interner::default);
static STONECUTTER_RECIPES: LazyLock<Interner<Box<[StoredStonecutterRecipe]>>> = LazyLock::new(Interner::default);

/// A recipe of the recipe book, as the server sent it
#[derive(Debug, PartialEq, Hash)]
pub struct StoredRecipe {
    display: Box<[u8]>,
    /// Java doesn't write everything that it reads. What would be lost stays as it is here, because the
    /// items in the grid are compared with it.
    exact: Option<Exact>,
    /// Only counts for a furnace
    furnace: FurnaceRecipeType,
    is_smithing: bool,
}

/// Only equal if everything is. A number that isn't equal to itself makes a recipe that nobody shares.
impl Eq for StoredRecipe {}

#[derive(Debug, PartialEq)]
struct Exact(Box<RecipeDisplayData>);

impl Hash for Exact {
    fn hash<H: Hasher>(&self, _: &mut H) {
        // Java has no such type. The bytes next to it differ as well, except for what is lost
    }
}

impl StoredRecipe {
    pub fn new(display: &RecipeDisplayData, category: i32) -> Self {
        let is_furnace = matches!(display, RecipeDisplayData::Furnace { .. });
        let bytes = display.to_bytes();
        let is_lost = RecipeDisplayData::from_bytes(&bytes).map_or(true, |read| read != *display);
        Self {
            display: bytes.into(),
            exact: is_lost.then(|| Exact(Box::new(display.clone()))),
            furnace: if is_furnace { FurnaceRecipeType::from_category(category) } else { FurnaceRecipeType::Furnace },
            is_smithing: matches!(display, RecipeDisplayData::Smithing { .. }),
        }
    }

    /// About how many bytes are kept for it
    pub fn size(&self) -> usize {
        // An empty slot is one byte for the server, but not here
        let exact = self.exact.as_ref().map_or(0, |_| self.display.len() * size_of::<SlotDisplay>());
        self.display.len() + exact
    }

    fn display(&self) -> Option<RecipeDisplayData> {
        if let Some(Exact(display)) = &self.exact {
            return Some((**display).clone());
        }
        // It was written here, so it can be read
        RecipeDisplayData::from_bytes(&self.display)
            .inspect_err(|error| tracing::error!("A stored recipe is broken: {error}"))
            .ok()
    }

    fn crafting(&self) -> Option<RecipeData> {
        RecipeData::from_display(self.display()?, self.furnace)
    }

    fn smithing(&self) -> Option<GeyserSmithingRecipe> {
        self.is_smithing.then(|| GeyserSmithingRecipe::from_display(self.display()?)).flatten()
    }
}

/// What the player knows about a recipe
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Entry {
    /// The number of the recipe on the server
    java_id: i32,
    /// The first network id of its recipes for Bedrock, counted from the first one of the page
    first: u32,
    /// How many recipes for Bedrock there are, each with the next network id
    count: u32,
    recipe: Interned<StoredRecipe>,
}

/// The recipes of one or more packets. They are the same for all players who got the same packets.
#[derive(Debug, PartialEq, Eq, Hash)]
struct Entries {
    /// In the order of the network ids
    entries: Box<[Entry]>,
    /// Their places in the order of `java_id`. Empty if that is the same order, as usual.
    by_java_id: Box<[u32]>,
}

impl Entries {
    fn new(entries: Vec<Entry>) -> Self {
        let mut by_java_id = Vec::new();
        if !entries.is_sorted_by_key(|entry| entry.java_id) {
            by_java_id.extend(0..entries.len() as u32);
            by_java_id.sort_unstable_by_key(|place| entries[*place as usize].java_id);
        }
        Self { entries: entries.into(), by_java_id: by_java_id.into() }
    }

    fn by_java_id(&self, java_id: i32) -> Option<&Entry> {
        let place = if self.by_java_id.is_empty() {
            self.entries.binary_search_by_key(&java_id, |entry| entry.java_id).ok()?
        } else {
            let id = |place: &u32| self.entries[*place as usize].java_id;
            self.by_java_id[self.by_java_id.binary_search_by_key(&java_id, id).ok()?] as usize
        };
        self.entries.get(place)
    }
}

struct Page {
    first_net_id: i32,
    recipes: Interned<Entries>,
}

impl Page {
    fn entries(&self) -> &[Entry] {
        &self.recipes.entries
    }

    fn find(&self, net_id: i32) -> Option<&Entry> {
        let net_id = u32::try_from(net_id.checked_sub(self.first_net_id)?).ok()?;
        let after = self.entries().partition_point(|entry| entry.first <= net_id);
        self.entries().get(after.checked_sub(1)?).filter(|entry| net_id - entry.first < entry.count)
    }
}

/// There are never more than a few pages, so this is fast for a book of any size
fn by_java_id(book: &[Page], java_id: i32) -> Option<&Entry> {
    book.iter().find_map(|page| page.recipes.by_java_id(java_id))
}

/// New recipes of the recipe book
pub struct NewRecipes<'a> {
    book: &'a RwLock<Vec<Page>>,
    added: HashSet<i32>,
    first_net_id: i32,
    next: u32,
    entries: Vec<Entry>,
}

impl NewRecipes<'_> {
    /// Whether the player knows the recipe already. The server sends the whole book again after a
    /// reconfiguration.
    pub fn is_known(&self, java_id: i32) -> bool {
        self.added.contains(&java_id) || by_java_id(&self.book.read(), java_id).is_some()
    }

    /// The first network id for the recipes that the next one becomes
    pub fn next_net_id(&self) -> i32 {
        self.first_net_id + self.next as i32
    }

    /// Adds a recipe that has become this many for Bedrock
    pub fn add(&mut self, java_id: i32, recipe: StoredRecipe, count: usize) {
        let recipe = RECIPES.intern(recipe);
        self.entries.push(Entry { java_id, first: self.next, count: count as u32, recipe });
        self.added.insert(java_id);
        self.next += count as u32;
    }
}

/// A recipe of the stonecutter
#[derive(Debug, PartialEq, Eq, Hash)]
struct StoredStonecutterRecipe {
    button_id: i32,
    /// The item as the server sends it
    output: Box<[u8]>,
}

#[derive(Default)]
struct StonecutterRecipes {
    first_net_id: i32,
    recipes: Interned<Box<[StoredStonecutterRecipe]>>,
}

/// All recipes of a player. The network ids are those of Bedrock.
pub struct RecipeCache {
    book: RwLock<Vec<Page>>,
    /// By their network ids, the oldest ones first
    learned: RwLock<VecDeque<(i32, Arc<RecipeData>)>>,
    learned_smithing: RwLock<VecDeque<Arc<GeyserSmithingRecipe>>>,
    stonecutter: RwLock<StonecutterRecipes>,

    /// For the recipes of the recipe book, which come in many packets
    book_budget: Mutex<RecipeBudget>,

    /// Whether `JavaUpdateRecipesTranslator` has run at least once this connection.
    ///
    /// Ported from Java's `session.getStonecutterRecipes() != null` null-check, which tells recipes that
    /// were never received from ones that were received and are empty.
    has_received_recipes: AtomicBool,

    /// Whether the next Java update-recipes packet must first rebuild the Bedrock client's base
    /// recipe set. This starts true, is cleared by finish-configuration's base packet, and is
    /// set true after every update because its dynamic recipe contents may differ.
    clean_recipes_required: AtomicBool,
}

impl Default for RecipeCache {
    fn default() -> Self {
        Self::new()
    }
}

impl RecipeCache {
    pub fn new() -> Self {
        Self {
            book: RwLock::default(),
            learned: RwLock::default(),
            learned_smithing: RwLock::default(),
            stonecutter: RwLock::default(),
            book_budget: Mutex::default(),
            has_received_recipes: AtomicBool::new(false),
            clean_recipes_required: AtomicBool::new(true),
        }
    }

    /// Collects recipes for the book. The network ids start with this one.
    pub fn new_recipes(&self, first_net_id: i32) -> NewRecipes<'_> {
        NewRecipes { book: &self.book, added: HashSet::new(), first_net_id, next: 0, entries: Vec::new() }
    }

    pub fn add_to_book(&self, recipes: NewRecipes<'_>) {
        let NewRecipes { first_net_id, entries, .. } = recipes;
        if entries.is_empty() {
            return;
        }
        let mut book = self.book.write();
        book.push(Page { first_net_id, recipes: PAGES.intern(Entries::new(entries)) });
        // Most later packets have a single recipe. This way there are never more than a few pages.
        while let [.., before, last] = book.as_slice() {
            if last.entries().len() * 2 <= before.entries().len() {
                break;
            }
            let Ok(offset) = u32::try_from(last.first_net_id - before.first_net_id) else { break };
            let moved = last.entries().iter().map(|entry| Entry { first: entry.first + offset, ..entry.clone() });
            let entries: Vec<_> = before.entries().iter().cloned().chain(moved).collect();
            let merged = Page { first_net_id: before.first_net_id, recipes: PAGES.intern(Entries::new(entries)) };
            book.pop();
            book.pop();
            book.push(merged);
        }
    }

    /// Whether the recipe book has the recipe, also if it became nothing for Bedrock
    ///
    /// Ported from: `JavaRecipeBookAddTranslator`'s `javaToBedrockRecipeIds.containsKey(contents.id())`
    pub fn has_java_recipe(&self, java_id: i32) -> bool {
        by_java_id(&self.book.read(), java_id).is_some()
    }

    /// What the client calls the recipes that these have become. The ones for smithing can't be locked,
    /// so they have none.
    pub fn bedrock_ids(&self, java_ids: &[i32]) -> Vec<String> {
        let book = self.book.read();
        let count = |java_id| {
            let entry = by_java_id(&book, java_id).filter(|entry| !entry.recipe.is_smithing);
            entry.map_or(0, |entry| entry.count as usize)
        };
        // Named twice they would be locked twice, and a small packet would become a large one
        let java_ids: IndexSet<i32> = java_ids.iter().copied().collect();
        let ids = |java_id| (0..count(java_id)).map(move |index| bedrock_recipe_id(java_id, index));
        java_ids.into_iter().flat_map(ids).collect()
    }

    /// What is left for recipes of the recipe book
    pub fn book_budget(&self) -> &Mutex<RecipeBudget> {
        &self.book_budget
    }

    /// Adds a recipe that was learned from its result, which takes the place of the oldest one
    pub fn learn(&self, net_id: i32, recipe: RecipeData) {
        push_learned(&mut self.learned.write(), (net_id, Arc::new(recipe)));
    }

    /// The crafting recipe with this network id, `None` for one of the smithing table
    pub fn crafting_recipe(&self, net_id: i32) -> Option<Arc<RecipeData>> {
        if let Some((_, recipe)) = self.learned.read().iter().find(|(id, _)| *id == net_id) {
            return Some(recipe.clone());
        }
        let recipe = self.book.read().iter().find_map(|page| page.find(net_id))?.recipe.clone();
        recipe.crafting().map(Arc::new)
    }

    /// The number of the recipe on the server, which can be placed with it. `None` for one that was learned from
    /// its result: the server doesn't know it.
    ///
    /// Ported from: `GeyserRecipe.id`, `GeyserRecipe.hasJavaId`
    pub fn java_recipe_id(&self, net_id: i32) -> Option<i32> {
        if self.learned.read().iter().any(|(id, _)| *id == net_id) {
            return None;
        }
        let java_id = self.book.read().iter().find_map(|page| page.find(net_id))?.java_id;
        Some(java_id).filter(|id| *id >= 0)
    }

    /// All crafting recipes, those that were learned first. Reading one is work, so stop when you have
    /// what you need.
    ///
    /// Ported from: `session.getCraftingRecipes().values()`
    pub fn crafting_recipes(&self) -> impl Iterator<Item = Arc<RecipeData>> {
        let learned: Vec<_> = self.learned.read().iter().rev().map(|(_, recipe)| recipe.clone()).collect();
        let pages: Vec<_> = self.book.read().iter().map(|page| page.recipes.clone()).collect();
        let book = pages.into_iter().flat_map(|page| {
            (0..page.entries.len()).filter_map(move |index| {
                let entry = &page.entries[index];
                if entry.count == 0 {
                    None
                } else {
                    entry.recipe.crafting().map(Arc::new)
                }
            })
        });
        learned.into_iter().chain(book)
    }

    /// Replaces the stonecutter recipes with those of a new recipe update. The first one has this
    /// network id, each other one has the next.
    pub fn set_stonecutter_recipes(&self, first_net_id: i32, recipes: &[GeyserStonecutterData]) {
        let store = |recipe: &GeyserStonecutterData| {
            let mut output = BytesMut::new();
            write_item_stack_template(&mut output, &recipe.output);
            StoredStonecutterRecipe { button_id: recipe.button_id, output: output[..].into() }
        };
        let recipes = STONECUTTER_RECIPES.intern(recipes.iter().map(store).collect());
        *self.stonecutter.write() = StonecutterRecipes { first_net_id, recipes };
        self.has_received_recipes.store(true, Ordering::Release);
    }

    pub fn stonecutter_recipe(&self, net_id: i32) -> Option<GeyserStonecutterData> {
        let stonecutter = self.stonecutter.read();
        let index = usize::try_from(net_id.checked_sub(stonecutter.first_net_id)?).ok()?;
        let StoredStonecutterRecipe { button_id, output } = stonecutter.recipes.get(index)?;
        let output = read_item_stack_template(&mut Bytes::copy_from_slice(output)).ok()?;
        Some(GeyserStonecutterData { button_id: *button_id, output })
    }

    /// Adds a smithing recipe that was learned from its result, which takes the place of the oldest one
    pub fn learn_smithing(&self, recipe: GeyserSmithingRecipe) {
        push_learned(&mut self.learned_smithing.write(), Arc::new(recipe));
    }

    /// All smithing recipes, those that were learned first
    pub fn smithing_recipes(&self) -> impl Iterator<Item = Arc<GeyserSmithingRecipe>> {
        let learned: Vec<_> = self.learned_smithing.read().iter().rev().cloned().collect();
        let book = self.book.read();
        let entries = book.iter().flat_map(Page::entries).filter(|entry| entry.recipe.is_smithing);
        let entries: Vec<_> = entries.map(|entry| entry.recipe.clone()).collect();
        learned.into_iter().chain(entries.into_iter().filter_map(|recipe| recipe.smithing().map(Arc::new)))
    }

    /// Whether recipes have ever been received this connection.
    ///
    /// Ported from Java's `session.getStonecutterRecipes() != null` check.
    pub fn has_received_recipes(&self) -> bool {
        self.has_received_recipes.load(Ordering::Acquire)
    }

    pub fn clean_recipes_required(&self) -> bool {
        self.clean_recipes_required.load(Ordering::Acquire)
    }

    pub fn set_clean_recipes_required(&self, required: bool) {
        self.clean_recipes_required.store(required, Ordering::Release);
    }

    /// Forgets the recipes that Java sends again with its recipe book after a recipe update, where
    /// the same recipe may have another id than before.
    pub fn clear_recipe_book(&self) {
        *self.book_budget.lock() = RecipeBudget::default();
        *self.book.write() = Vec::new();
        *self.learned.write() = VecDeque::new();
        *self.learned_smithing.write() = VecDeque::new();
    }

    /// Clears all recipes, but the player still has received some
    ///
    /// Ported from: `JavaFinishConfigurationTranslator` for a client that is in the game already
    pub fn clear_registered_recipes(&self) {
        self.clear_recipe_book();
        *self.stonecutter.write() = StonecutterRecipes::default();
    }
}

fn push_learned<T>(learned: &mut VecDeque<T>, recipe: T) {
    if learned.len() >= MAX_LEARNED {
        learned.pop_front();
    }
    learned.push_back(recipe);
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::data::ItemStackTemplate;

    use super::*;
    use crate::inventory::recipe::GeyserShapelessRecipe;

    fn shapeless(item: i32) -> RecipeDisplayData {
        RecipeDisplayData::Shapeless {
            ingredients: vec![SlotDisplay::Item(item), SlotDisplay::Empty],
            result: SlotDisplay::Item(item + 1),
            crafting_station: SlotDisplay::Empty,
        }
    }

    /// Adds the recipes with this number for the server, each as that many for Bedrock
    fn add(cache: &RecipeCache, first_net_id: i32, recipes: &[(i32, usize)]) -> i32 {
        let mut new = cache.new_recipes(first_net_id);
        for (java_id, count) in recipes {
            assert!(!new.is_known(*java_id));
            new.add(*java_id, StoredRecipe::new(&shapeless(*java_id), 0), *count);
            assert!(new.is_known(*java_id));
        }
        let next = new.next_net_id();
        cache.add_to_book(new);
        next
    }

    fn output(cache: &RecipeCache, net_id: i32) -> Option<SlotDisplay> {
        cache.crafting_recipe(net_id).map(|recipe| recipe.result().clone())
    }

    #[test]
    fn recipes_are_found_by_every_network_id_they_have() {
        let cache = RecipeCache::new();
        assert_eq!(add(&cache, 10, &[(7, 2), (3, 0), (5, 1), (4, 0)]), 13);
        let found = [9, 10, 11, 12, 13].map(|net_id| output(&cache, net_id));
        let item = |id| Some(SlotDisplay::Item(id));
        assert_eq!(found, [None, item(8), item(8), item(6), None]);
        // Once each, and not the ones that the client doesn't have
        assert_eq!(cache.crafting_recipes().count(), 2);

        assert!([3, 4, 5, 7].iter().all(|java_id| cache.has_java_recipe(*java_id)) && !cache.has_java_recipe(6));
        assert_eq!([9, 10, 11, 12].map(|net_id| cache.java_recipe_id(net_id)), [None, Some(7), Some(7), Some(5)]);
        let RecipeData::Shapeless(learned) = &*cache.crafting_recipe(12).unwrap() else { panic!("it has no shape") };
        cache.learn(20, RecipeData::Shapeless(learned.clone()));
        assert!(cache.crafting_recipe(20).is_some() && cache.java_recipe_id(20).is_none());
        // Not in the order of their numbers, and one is named twice
        assert_eq!(cache.bedrock_ids(&[5, 3, 7, 6, 7]), ["5_0", "7_0", "7_1"]);
        cache.clear_recipe_book();
        assert!(output(&cache, 10).is_none() && !cache.has_java_recipe(3));
    }

    #[test]
    fn many_small_packets_become_few_pages() {
        let cache = RecipeCache::new();
        let mut net_id = add(&cache, 5, &(0..100).map(|id| (id, 1)).collect::<Vec<_>>());
        for java_id in 100..1000 {
            net_id = add(&cache, net_id, &[(java_id, (java_id % 3) as usize)]);
            // Something else can take ids in between
            net_id += java_id % 2;
        }
        assert!(cache.book.read().len() < 12, "{}", cache.book.read().len());

        let mut net_id = 105;
        for java_id in 100..1000 {
            for index in 0..java_id % 3 {
                assert_eq!(output(&cache, net_id), Some(SlotDisplay::Item(java_id + 1)), "{java_id} {index}");
                net_id += 1;
            }
            if java_id % 2 == 1 {
                assert_eq!(output(&cache, net_id), None);
                net_id += 1;
            }
        }
    }

    #[test]
    fn players_share_the_same_recipes() {
        let (one, other) = (RecipeCache::new(), RecipeCache::new());
        let recipes: Vec<_> = (5000..5100).map(|id| (id, 1)).collect();
        add(&one, 5, &recipes);
        // The network ids don't have to be the same
        add(&other, 9, &recipes);
        assert!(Interned::ptr_eq(&one.book.read()[0].recipes, &other.book.read()[0].recipes));

        // One learns something, which is not for the other one
        add(&one, 200, &[(6000, 1)]);
        assert!(one.has_java_recipe(6000) && !other.has_java_recipe(6000));
        // Players who know other recipes still share the ones they both know
        let third = RecipeCache::new();
        add(&third, 5, &recipes[50..]);
        let recipe = |cache: &RecipeCache, index: usize| cache.book.read()[0].entries()[index].recipe.clone();
        assert!(Interned::ptr_eq(&recipe(&third, 0), &recipe(&one, 50)));

        let stonecutter = |count| {
            let output = ItemStackTemplate { item_id: 77, count, data_components: Default::default() };
            GeyserStonecutterData { button_id: count, output }
        };
        one.set_stonecutter_recipes(5, &[stonecutter(1), stonecutter(2)]);
        other.set_stonecutter_recipes(20, &[stonecutter(1), stonecutter(2)]);
        assert!(Interned::ptr_eq(&one.stonecutter.read().recipes, &other.stonecutter.read().recipes));
        let recipe =
            |net_id| other.stonecutter_recipe(net_id).map(|it| (it.button_id, it.output.item_id, it.output.count));
        assert_eq!([19, 20, 21, 22].map(recipe), [None, Some((1, 77, 1)), Some((2, 77, 2)), None]);
    }

    #[test]
    fn a_furnace_keeps_its_station() {
        let display = RecipeDisplayData::Furnace {
            ingredient: SlotDisplay::Item(1),
            fuel: SlotDisplay::AnyFuel,
            result: SlotDisplay::Item(2),
            crafting_station: SlotDisplay::Item(3),
            duration: 200,
            experience: 0.5,
        };
        let cache = RecipeCache::new();
        let mut new = cache.new_recipes(5);
        for (java_id, category) in [(1, 4), (2, 7), (3, 12)] {
            new.add(java_id, StoredRecipe::new(&display, category), 1);
        }
        cache.add_to_book(new);
        let station = |net_id| match &*cache.crafting_recipe(net_id).unwrap() {
            RecipeData::Shapeless(recipe) => recipe.tag,
            RecipeData::Shaped(_) => panic!("a furnace has no shape"),
        };
        assert_eq!([5, 6, 7].map(station), ["furnace", "blast_furnace", "smoker"]);
    }

    /// The items in the grid are compared with the ingredients, so nothing may change
    #[test]
    fn ingredients_keep_their_components() {
        use geyserite_protocol_java::data::{
            read_data_component_patch, DataComponentType, Enchantment, ItemEnchantments,
        };

        let mut components = geyserite_protocol_java::data::DataComponents::new();
        let name = r##"{"bold":true,"extra":[{"color":"#FF0000","text":"b"},"c"],"text":"a","with":[1,2.5]}"##;
        components.set_custom_name(name.to_string());
        components.set_damage(7);
        components.set_enchantments(ItemEnchantments {
            enchantments: vec![Enchantment { id: 9, level: 1 }, Enchantment { id: 3, level: 2 }],
        });
        components.mark_removed(DataComponentType::Lore);
        let mut sent = BytesMut::new();
        geyserite_protocol_java::data::write_data_component_patch(&mut sent, &components, false);
        // What a server sends, as it is read for an item in a slot
        let components = read_data_component_patch(&mut sent.freeze()).unwrap();
        let item = SlotDisplay::ItemStack(ItemStackTemplate { item_id: 5, count: 1, data_components: components });

        let display = RecipeDisplayData::Shaped {
            width: 1,
            height: 1,
            ingredients: vec![item.clone()],
            result: item.clone(),
            crafting_station: SlotDisplay::Empty,
        };
        let cache = RecipeCache::new();
        let mut new = cache.new_recipes(5);
        new.add(1, StoredRecipe::new(&display, 0), 1);
        cache.add_to_book(new);
        let RecipeData::Shaped(recipe) = &*cache.crafting_recipe(5).unwrap() else { panic!("it has a shape") };
        assert_eq!((&recipe.ingredients[..], &recipe.output), (&[item.clone()][..], &item));
        assert_eq!((recipe.width, recipe.height), (1, 1));
    }

    #[test]
    fn only_the_newest_learned_recipes_stay() {
        let cache = RecipeCache::new();
        let recipe =
            |id| RecipeData::Shapeless(GeyserShapelessRecipe::new(vec![SlotDisplay::Item(id)], SlotDisplay::Item(id)));
        add(&cache, 5, &[(1, 1)]);
        for net_id in 100..100 + MAX_LEARNED as i32 + 10 {
            cache.learn(net_id, recipe(net_id));
        }
        assert_eq!(cache.crafting_recipes().count(), MAX_LEARNED + 1);
        assert_eq!((output(&cache, 109), output(&cache, 110)), (None, Some(SlotDisplay::Item(110))));
        // Those of the server stay
        assert_eq!(output(&cache, 5), Some(SlotDisplay::Item(2)));

        let smithing = |id| GeyserSmithingRecipe {
            template: SlotDisplay::Item(id),
            base: SlotDisplay::Item(id),
            addition: SlotDisplay::Item(id),
            output: None,
        };
        (0..100).for_each(|id| cache.learn_smithing(smithing(id)));
        assert_eq!(cache.smithing_recipes().count(), MAX_LEARNED);
        assert_eq!(cache.smithing_recipes().next().unwrap().base, SlotDisplay::Item(99));
    }

    #[test]
    fn smithing_recipes_are_neither_crafted_nor_locked() {
        let display = RecipeDisplayData::Smithing {
            template: SlotDisplay::Item(1),
            base: SlotDisplay::Item(2),
            addition: SlotDisplay::Item(3),
            result: SlotDisplay::Item(4),
            crafting_station: SlotDisplay::Empty,
        };
        let cache = RecipeCache::new();
        let mut new = cache.new_recipes(5);
        new.add(1, StoredRecipe::new(&display, 0), 2);
        cache.add_to_book(new);
        assert!(cache.has_java_recipe(1) && cache.bedrock_ids(&[1]).is_empty());
        assert!(cache.crafting_recipe(5).is_none() && cache.crafting_recipes().next().is_none());
        let recipe = cache.smithing_recipes().next().unwrap();
        assert_eq!((&recipe.base, &recipe.output), (&SlotDisplay::Item(2), &Some(SlotDisplay::Item(4))));
    }

    #[test]
    fn clearing_keeps_that_recipes_were_received() {
        let cache = RecipeCache::new();
        assert!(!cache.has_received_recipes());
        add(&cache, 5, &[(1, 1)]);
        let output = ItemStackTemplate { item_id: 1, count: 1, data_components: Default::default() };
        cache.set_stonecutter_recipes(5, &[GeyserStonecutterData { button_id: 0, output }]);

        cache.clear_registered_recipes();
        assert!(!cache.has_java_recipe(1) && cache.stonecutter_recipe(5).is_none());
        assert!(cache.has_received_recipes());
    }

    #[test]
    fn clean_recipe_state_matches_java_session_lifecycle() {
        let cache = RecipeCache::new();
        assert!(cache.clean_recipes_required());
        cache.set_clean_recipes_required(false);
        assert!(!cache.clean_recipes_required());
    }
}
