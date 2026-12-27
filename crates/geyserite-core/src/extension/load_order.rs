//! Which extensions can be loaded together, and in which order
//!
//! Of the class in Java, this is what is left when extensions are not read from jars.
//!
//! On purpose, only the extensions that can't be loaded are left out. In Java, one with the wrong API
//! version keeps all from being loaded (the `return` for it was in a lambda once), a refused one
//! mostly ends in an exception, and circles either do that as well or are loaded despite the message.
//!
//! Ported from: org/geysermc/geyser/extension/GeyserExtensionLoader.java

use std::sync::Arc;

use geyserite_api::GEYSER_API_VERSION;

use super::{Extension, ExtensionDescription, LoadOrder};
use crate::text::GeyserLocale;

type Extensions = Vec<Arc<dyn Extension>>;

/// Leaves out what can't be loaded and says why. The others keep their order as far as their
/// dependencies allow it.
pub(super) fn load_order(mut extensions: Extensions) -> Extensions {
    extensions.retain(|extension| fits_the_api(extension.description()));
    // Whoever needs one that is refused is refused as well, so every time needs another look
    loop {
        let known = extensions.len();
        let mut refused = without_dependencies(&extensions);
        if refused.is_empty() {
            match sort(&extensions) {
                Ok(order) => return order.into_iter().map(|index| extensions[index].clone()).collect(),
                Err(cycle) => refused = cycle,
            }
        }
        let mut index = 0..known;
        extensions.retain(|_| !refused.contains(&index.next().expect("one for each")));
    }
}

fn id(extension: &Arc<dyn Extension>) -> &str {
    extension.description().id()
}

fn refuse(reason: &str, arguments: &[&str]) {
    let key = format!("geyser.extensions.load.{reason}");
    tracing::error!("{}", GeyserLocale::get_locale_string_log_args(&key, arguments));
}

/// Whether we have everything that was in the API the extension is written for
fn fits_the_api(description: &ExtensionDescription) -> bool {
    let mut ours = GEYSER_API_VERSION.split('.').map(|part| part.parse().expect("a version of three numbers"));
    let ours: [u32; 3] = std::array::from_fn(|_| ours.next().expect("a version of three numbers"));
    let asked = [description.human_api_version(), description.major_api_version(), description.minor_api_version()];
    if asked[0] == ours[0] && asked <= ours {
        return true;
    }
    let (name, version) = (description.name(), description.api_version());
    if asked[0] == 1 {
        tracing::warn!(
            "The extension {name} requested the Base API version {version}, which is deprecated in favor of specifying the Geyser API version. Please update the extension, or contact its developer."
        );
        return true;
    }
    refuse("failed_api_version", &[name, &version]);
    false
}

/// The extensions that need one that isn't there, or are too old to have dependencies
fn without_dependencies(extensions: &Extensions) -> Vec<usize> {
    let mut refused = Vec::new();
    for (index, extension) in extensions.iter().enumerate() {
        let description = extension.description();
        let (there, missing): (Vec<_>, Vec<_>) = description
            .dependencies()
            .iter()
            .partition(|(dependency, _)| extensions.iter().any(|other| id(other) == *dependency));
        let mut missing: Vec<_> = missing.into_iter().filter(|(_, it)| it.required).map(|(name, _)| name).collect();
        missing.sort();
        for dependency in &missing {
            refuse("failed_dependency_missing", &[description.id(), dependency]);
        }
        let too_old = !there.is_empty() && !description.can_use_dependencies();
        if too_old {
            refuse("failed_cannot_use_dependencies", &[description.id(), &description.api_version()]);
        }
        if too_old || !missing.is_empty() {
            refused.push(index);
        }
    }
    refused
}

/// The order to load the extensions in, or those that wait for each other
fn sort(extensions: &Extensions) -> Result<Vec<usize>, Vec<usize>> {
    let wants = |index: usize, other: usize, load| {
        let dependency = extensions[index].description().dependencies().get(id(&extensions[other]));
        dependency.is_some_and(|it| it.load == load)
    };
    let mut order = Vec::new();
    while order.len() < extensions.len() {
        // What has to be loaded before this one and isn't yet
        let waits_for = |index| {
            (0..extensions.len()).find(|&other| {
                !order.contains(&other)
                    && (wants(index, other, LoadOrder::Before) || wants(other, index, LoadOrder::After))
            })
        };
        let mut waiting = (0..extensions.len()).filter(|index| !order.contains(index));
        if let Some(next) = waiting.clone().find(|&index| waits_for(index).is_none()) {
            order.push(next);
            continue;
        }

        // Everything left waits, so following it leads into a circle
        let mut path = vec![waiting.next().expect("not all have an order")];
        loop {
            let last = path[path.len() - 1];
            let next = waits_for(last).expect("everything left waits");
            let known = path.iter().position(|&index| index == next);
            path.push(next);
            if let Some(start) = known {
                let circle = path.split_off(start);
                for pair in circle.windows(2) {
                    refuse("failed_cyclical_dependencies", &[id(&extensions[pair[0]]), id(&extensions[pair[1]])]);
                }
                return Err(circle);
            }
        }
    }
    Ok(order)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::GeyserEventBus;
    use crate::extension::description::ExtensionDescriptionBuilder;
    use crate::extension::Dependency;
    use crate::privacy::tests::logged;

    struct Test(ExtensionDescription);

    impl Extension for Test {
        fn description(&self) -> &ExtensionDescription {
            &self.0
        }

        fn enable(&self, _: &GeyserEventBus) -> anyhow::Result<()> {
            Ok(())
        }
    }

    const NEEDS: Dependency = Dependency { required: true, load: LoadOrder::Before };
    const LIKES: Dependency = Dependency { required: false, load: LoadOrder::Before };
    const LEADS: Dependency = Dependency { required: true, load: LoadOrder::After };

    /// The order of extensions, given what they have to do with others
    fn order(extensions: &[(&str, &[(&str, Dependency)])]) -> Vec<String> {
        order_with_api("2.9.0", extensions)
    }

    fn order_with_api(api: &str, extensions: &[(&str, &[(&str, Dependency)])]) -> Vec<String> {
        let extensions = extensions.iter().map(|(id, dependencies)| {
            let builder = ExtensionDescriptionBuilder::new().id(*id).version("1").api_version(api);
            let builder = dependencies.iter().fold(builder, |it, (id, wish)| it.dependency(*id, wish.clone()));
            Arc::new(Test(builder.build().unwrap())) as Arc<dyn Extension>
        });
        load_order(extensions.collect()).iter().map(|it| id(it).to_owned()).collect()
    }

    #[test]
    fn dependencies_decide_the_order() {
        assert_eq!(order(&[("a", &[]), ("b", &[]), ("c", &[])]), ["a", "b", "c"]);
        assert_eq!(order(&[("a", &[("b", NEEDS)]), ("b", &[("c", LIKES)]), ("c", &[])]), ["c", "b", "a"]);
        assert_eq!(order(&[("a", &[]), ("b", &[]), ("c", &[("a", LEADS)])]), ["b", "c", "a"]);
    }

    #[test]
    fn only_a_required_dependency_has_to_be_there() {
        assert_eq!(order(&[("a", &[("missing", LIKES)]), ("b", &[])]), ["a", "b"]);
        assert_eq!(order(&[("a", &[("missing", NEEDS)]), ("b", &[])]), ["b"]);
        // The one it needs is refused itself
        assert_eq!(order(&[("a", &[("b", NEEDS)]), ("b", &[("missing", NEEDS)]), ("c", &[("a", LIKES)])]), ["c"]);
    }

    #[test]
    fn circles_are_refused_and_who_needs_them() {
        assert_eq!(order(&[("a", &[("b", NEEDS)]), ("b", &[("a", NEEDS)]), ("c", &[])]), ["c"]);
        assert_eq!(order(&[("a", &[("a", NEEDS)]), ("b", &[])]), ["b"]);
        let circle: &[_] = &[("d", NEEDS)];
        assert_eq!(order(&[("a", circle), ("b", &[("d", LIKES)]), ("c", circle), ("d", &[("c", NEEDS)])]), ["b"]);
    }

    #[test]
    fn the_api_must_not_be_newer_than_ours() {
        for (version, fits) in [
            ("2.13.0", true),
            ("2.12.9", true),
            ("2.0.0", true),
            ("1.0.0", true),
            ("2.13.1", false),
            ("2.14.0", false),
            ("3.0.0", false),
        ] {
            assert_eq!(!order_with_api(version, &[("a", &[])]).is_empty(), fits, "{version}");
        }
    }

    #[test]
    fn says_why_an_extension_is_refused() {
        GeyserLocale::load("en_US").unwrap();
        let message = |api, extensions| logged(|| drop(order_with_api(api, extensions)));
        let needs_b: (&str, &[_]) = ("a", &[("b", NEEDS)]);
        for (api, extensions, expected) in [
            ("2.9.0", &[needs_b][..], "Cannot load extension a due to missing required dependency b!"),
            ("2.8.3", &[needs_b, ("b", &[])], "The specified api version (2.8.3) does not support dependencies."),
            ("2.9.0", &[needs_b, ("b", &[("a", NEEDS)])], "a depends on extension b, which indirectly depends on a!"),
            ("3.0.0", &[("a", &[])], "Couldn't load extension a: Wrong API version, current version: 3.0.0"),
            ("1.0.0", &[("a", &[])], "The extension a requested the Base API version 1.0.0, which is deprecated"),
        ] {
            let message = message(api, extensions);
            assert!(message.contains(expected), "{expected:?} is not in {message}");
        }
    }

    #[test]
    fn dependencies_need_api_2_9() {
        let extensions: &[(&str, &[_])] = &[("a", &[("b", NEEDS)]), ("b", &[("missing", LIKES)])];
        assert_eq!(order_with_api("2.8.3", extensions), ["b"]);
        assert_eq!(order_with_api("2.10.0", extensions), ["b", "a"]);
    }
}
