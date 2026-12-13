//! libstdc++ `std::unordered_map` iteration, GNU 64-bit reference.
//! GCC14 libstdc++: functional_hash.h, hashtable.h::_M_insert_bucket_begin
//! /_M_rehash_aux(true_type), hashtable_c++0x.cc::_Prime_rehash_policy.
//! Only operator[] insertion, lookup and iteration are needed: no reserve/erase.

/// 64-bit hash value for the shared hashtable, pinned to the
/// reference `size_t` width even on 32-bit targets.
pub(crate) trait GccHashKey {
    fn gcc_hash(&self) -> u64;
}

impl GccHashKey for i32 {
    fn gcc_hash(&self) -> u64 {
        // libstdc++ `hash<int>` is the identity on the value.
        *self as i64 as u64
    }
}

impl GccHashKey for Vec<u32> {
    fn gcc_hash(&self) -> u64 {
        // `FilamentSequenceHash` (GCodeProcessor.hpp:201-208): the
        // OR of `1 << f` over the set; ids at or past the word width
        // contribute nothing (the upstream shift is undefined there).
        self.iter()
            .fold(0u64, |hash, f| hash | 1u64.checked_shl(*f).unwrap_or(0))
    }
}

#[derive(Default)]
pub(crate) struct GccHashMap<K: GccHashKey + PartialEq, V> {
    nodes: Vec<Node<K, V>>,
    buckets: Vec<Option<usize>>,
    head: Option<usize>,
    growth: usize,
}

struct Node<K, V> {
    key: K,
    value: V,
    next: Option<usize>,
    previous: Option<usize>,
}

// The exact _M_next_bkt(max(floor(min_bkts)+1, old*2)) sequence with load=1,
// single insertion and no reserve. The final entry covers every distinct key.
// Source prime table: libstdc++-v3/src/shared/hashtable-aux.cc::__prime_list.
const GROWTH: &[u64] = &[
    13, 29, 59, 127, 257, 541, 1109, 2357, 5087, 10273, 20753, 42043, 85229, 172933, 351061,
    712697, 1447153, 2938679, 5967347, 12117689, 24607243, 49969847, 101473717, 206062531,
    418451333, 849749479, 1725587117, 3504151727, 8589934583,
];

impl<K: GccHashKey + PartialEq, V> GccHashMap<K, V> {
    fn bucket(&self, key: &K) -> usize {
        (key.gcc_hash() % self.buckets.len() as u64) as usize
    }

    fn find(&self, key: &K) -> Option<usize> {
        if self.buckets.is_empty() {
            return None;
        }
        let bucket = self.bucket(key);
        let mut next = self.buckets[bucket];
        while let Some(index) = next {
            let node = &self.nodes[index];
            if self.bucket(&node.key) != bucket {
                break;
            }
            if &node.key == key {
                return Some(index);
            }
            next = node.next;
        }
        None
    }

    pub(crate) fn get(&self, key: &K) -> Option<&V> {
        self.find(key).map(|index| &self.nodes[index].value)
    }

    pub(crate) fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        self.find(key).map(|index| &mut self.nodes[index].value)
    }

    pub(crate) fn insert(&mut self, key: K, value: V) {
        if self.find(&key).is_some() {
            return;
        }
        if self.nodes.len() + 1 > self.buckets.len() {
            self.buckets = vec![None; GROWTH[self.growth] as usize];
            self.growth += 1;
            let mut next = self.head.take();
            while let Some(index) = next {
                next = self.nodes[index].next;
                self.link(index);
            }
        }
        let index = self.nodes.len();
        self.nodes.push(Node {
            key,
            value,
            next: None,
            previous: None,
        });
        self.link(index);
    }

    fn link(&mut self, index: usize) {
        let bucket = self.bucket(&self.nodes[index].key);
        let (previous, next) = match self.buckets[bucket] {
            Some(first) => (self.nodes[first].previous, Some(first)),
            None => (None, self.head),
        };
        self.nodes[index].previous = previous;
        self.nodes[index].next = next;
        if let Some(previous) = previous {
            self.nodes[previous].next = Some(index);
        } else {
            self.head = Some(index);
        }
        if let Some(next) = next {
            self.nodes[next].previous = Some(index);
        }
        self.buckets[bucket] = Some(index);
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&K, &V)> + '_ {
        let mut next = self.head;
        std::iter::from_fn(move || {
            let node = &self.nodes[next?];
            next = node.next;
            Some((&node.key, &node.value))
        })
    }
}

/// The `unordered_map<int,float>` accumulation view used by the
/// wipe-tower depth pass: operator[] adds into the stored value.
#[derive(Default)]
pub(crate) struct GccIntHashMap {
    inner: GccHashMap<i32, f32>,
}

impl GccIntHashMap {
    pub(crate) fn get(&self, key: i32) -> f32 {
        self.inner.get(&key).copied().unwrap_or(0.0)
    }

    pub(crate) fn add(&mut self, key: i32, depth: f32) {
        if let Some(value) = self.inner.get_mut(&key) {
            *value += depth;
            return;
        }
        self.inner.insert(key, depth);
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (i32, f32)> + '_ {
        self.inner.iter().map(|(key, value)| (*key, *value))
    }
}
