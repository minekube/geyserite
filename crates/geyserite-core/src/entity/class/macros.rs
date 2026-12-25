//! No Java counterpart: Java has inheritance.

/// Declares the methods of [`EntityClass`](super::EntityClass). The body of a method is what the
/// class `Entity` does, or nothing if only its subclasses have the method.
macro_rules! entity_methods {
    ($(
        $(#[$meta:meta])*
        fn $name:ident($cx:ident $(, $arg:ident: $ty:ty)*) $(-> $ret:ty)? $body:block
    )*) => {
        pub trait EntityClass: Any + Send + Sync {
            fn parent(&self) -> Option<&dyn EntityClass>;

            $(
                $(#[$meta])*
                fn $name(&self, $cx: Cx, $($arg: $ty),*) $(-> $ret)? {
                    match self.parent() {
                        Some(parent) => parent.$name($cx, $($arg),*),
                        None => $body,
                    }
                }
            )*
        }
    };
}

/// The parent class is the field `parent`.
macro_rules! inherit {
    () => {
        fn parent(&self) -> Option<&dyn $crate::entity::class::EntityClass> {
            Some(&self.parent)
        }
    };
}
