//! Which extensions can be loaded together, and in which order
//!
//! Of the class in Java, this is what is left when extensions are not read from jars.
//!
//! Ported from: org/geysermc/geyser/extension/GeyserExtensionLoader.java

use std::sync::Arc;

use super::{Extension, LoadOrder};
use crate::text::GeyserLocale;

type Extensions = Vec<Arc<dyn Extension>>;

/// Leaves out what can't be loaded and says why. The others keep their order as far as their
/// dependencies allow it.
pub(super) fn load_order(mut extensions: Extensions) -> Extensions {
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
                !order.contains(&other) && (wants(index, other, LoadOrder::Before) || wants(other, index, LoadOrder::After))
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
    use crate::extension::{Dependency, ExtensionDescription};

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
    fn dependencies_need_api_2_9() {
        let extensions: &[(&str, &[_])] = &[("a", &[("b", NEEDS)]), ("b", &[("missing", LIKES)])];
        assert_eq!(order_with_api("2.8.3", extensions), ["b"]);
        assert_eq!(order_with_api("2.10.0", extensions), ["b", "a"]);
    }
}
