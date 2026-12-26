#[cfg(not(all()))]
use alloc::{string::String, vec::Vec};
use core::ops::Range;

use crate::text::backend::{AttrsOwned, HashMap, ShapeGlyph};

/// How many new runs come between two looks at what is still in use: more words
/// than a page has. Four times as many are the most kept, some megabytes.
const SPELL: usize = 4096;

/// Key for caching shape runs.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct ShapeRunKey {
    pub text: String,
    /// Which way the run goes. (Axui's addition.)
    pub rtl: bool,
    pub default_attrs: AttrsOwned,
    pub attrs_spans: Vec<(Range<usize>, AttrsOwned)>,
}

/// A helper structure for caching shape runs.
#[derive(Clone, Default)]
pub struct ShapeRunCache {
    age: u64,
    /// The runs that came since the last look.
    fresh: usize,
    cache: HashMap<ShapeRunKey, (u64, Vec<ShapeGlyph>)>,
}

impl ShapeRunCache {
    /// Get cache item, updating age if found
    pub fn get(&mut self, key: &ShapeRunKey) -> Option<&Vec<ShapeGlyph>> {
        self.cache.get_mut(key).map(|(age, glyphs)| {
            *age = self.age;
            &*glyphs
        })
    }

    /// Insert cache item with current age. Every so many new runs, those that
    /// were not asked for in the meantime go. (Axui's addition.)
    pub fn insert(&mut self, key: ShapeRunKey, glyphs: Vec<ShapeGlyph>) {
        self.fresh += 1;
        if self.fresh >= SPELL {
            self.fresh = 0;
            self.trim(0);
            if self.cache.len() > 4 * SPELL {
                self.cache.clear();
            }
        }
        self.cache.insert(key, (self.age, glyphs));
    }

    /// Remove anything in the cache with an age older than `keep_ages`
    pub fn trim(&mut self, keep_ages: u64) {
        self.cache
            .retain(|_key, (age, _glyphs)| *age + keep_ages >= self.age);
        // Increase age
        self.age += 1;
    }
}

impl core::fmt::Debug for ShapeRunCache {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("ShapeRunCache").finish()
    }
}

#[cfg(test)]
mod axui_tests {
    use super::*;
    use crate::text::backend::Attrs;

    fn key(word: usize) -> ShapeRunKey {
        ShapeRunKey {
            text: word.to_string(),
            rtl: false,
            default_attrs: AttrsOwned::new(&Attrs::new()),
            attrs_spans: Vec::new(),
        }
    }

    #[test]
    fn what_is_in_use_stays_and_the_rest_goes() {
        let mut cache = ShapeRunCache::default();
        cache.insert(key(0), Vec::new());
        cache.insert(key(1), Vec::new());
        for word in 2..5 * SPELL {
            cache.insert(key(word), Vec::new());
            assert!(cache.get(&key(0)).is_some());
            assert!(cache.cache.len() <= 2 * SPELL + 1);
        }
        assert!(cache.get(&key(1)).is_none());
    }
}
