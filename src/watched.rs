//! Things that count how often they may have been changed, so that what was worked
//! out from them can be kept for as long as nobody has touched them (see `kept`).

use std::ops::{Deref, DerefMut};

/// Something that anyone may read, and that notes whenever anyone asks to change it.
#[derive(Clone, Debug, Default)]
pub struct Watched<T> {
    value: T,
    changes: u64,
    /// How many of those were only to numbers that hardly anything goes by.
    slight: u64,
}

impl<T> Watched<T> {
    /// How often it may have been changed so far.
    pub(crate) fn changes(&self) -> u64 {
        self.changes
    }

    /// The same as `&mut`, for a change that makes no difference to anything that is kept.
    pub(crate) fn quietly(&mut self) -> &mut T {
        &mut self.value
    }

    /// The same as `&mut`, for a change to what someone has or feels and not to who they are, where they live or whom they belong to.
    pub(crate) fn slightly(&mut self) -> &mut T {
        self.changes += 1;
        self.slight += 1;
        &mut self.value
    }

    /// How often it may have been changed other than `slightly`.
    pub(crate) fn upheavals(&self) -> u64 {
        self.changes - self.slight
    }

    /// Note a change that `quietly` made after all.
    pub(crate) fn touch(&mut self) {
        self.changes += 1;
    }
}

impl<T> From<T> for Watched<T> {
    fn from(value: T) -> Self {
        Watched { value, changes: 0, slight: 0 }
    }
}

impl<T> Deref for Watched<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> DerefMut for Watched<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.changes += 1;
        &mut self.value
    }
}

impl<'a, T> IntoIterator for &'a Watched<T>
where
    &'a T: IntoIterator,
{
    type Item = <&'a T as IntoIterator>::Item;
    type IntoIter = <&'a T as IntoIterator>::IntoIter;

    fn into_iter(self) -> Self::IntoIter {
        (&self.value).into_iter()
    }
}

impl<'a, T> IntoIterator for &'a mut Watched<T>
where
    &'a mut T: IntoIterator,
{
    type Item = <&'a mut T as IntoIterator>::Item;
    type IntoIter = <&'a mut T as IntoIterator>::IntoIter;

    fn into_iter(self) -> Self::IntoIter {
        (&mut **self).into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_asking_to_change_something_counts() {
        let mut w: Watched<Vec<u32>> = vec![1, 2].into();
        assert_eq!((w.len(), w[1], w.iter().sum::<u32>(), w.changes()), (2, 2, 3, 0));
        w.quietly().push(3);
        assert_eq!((w.len(), w.changes()), (3, 0));
        w.push(4);
        w[0] = 5;
        for x in &mut w {
            *x += 1;
        }
        assert_eq!((w.as_slice(), w.changes()), (&[6, 3, 4, 5][..], 3));
        w.touch();
        assert_eq!(w.changes(), 4);
        w.slightly()[0] = 7;
        assert_eq!((w[0], w.changes(), w.upheavals()), (7, 5, 4));
    }
}
