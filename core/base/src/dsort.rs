const INTROSORT_SIZE_THRESHOLD: usize = 16;

pub fn array_sort<T>(keys: &mut [T], mut cmp: impl FnMut(&T, &T) -> i32) {
    if keys.len() > 1 {
        let log2 = (usize::BITS - 1 - keys.len().leading_zeros()) as i32;
        intro_sort(keys, 2 * (log2 + 1), &mut cmp);
    }
}

#[inline]
pub fn compare_f32(a: f32, b: f32) -> i32 {
    if a < b {
        return -1;
    }
    if a > b {
        return 1;
    }
    if a == b {
        return 0;
    }
    if a.is_nan() {
        if b.is_nan() { 0 } else { -1 }
    } else {
        1
    }
}

#[inline]
pub fn compare_f64(a: f64, b: f64) -> i32 {
    if a < b {
        return -1;
    }
    if a > b {
        return 1;
    }
    if a == b {
        return 0;
    }
    if a.is_nan() {
        if b.is_nan() { 0 } else { -1 }
    } else {
        1
    }
}

fn intro_sort<T>(keys: &mut [T], mut depth_limit: i32, cmp: &mut impl FnMut(&T, &T) -> i32) {
    let mut partition_size = keys.len();
    while partition_size > 1 {
        if partition_size <= INTROSORT_SIZE_THRESHOLD {
            if partition_size == 2 {
                swap_if_greater(keys, cmp, 0, 1);
                return;
            }
            if partition_size == 3 {
                swap_if_greater(keys, cmp, 0, 1);
                swap_if_greater(keys, cmp, 0, 2);
                swap_if_greater(keys, cmp, 1, 2);
                return;
            }
            insertion_sort(&mut keys[..partition_size], cmp);
            return;
        }
        if depth_limit == 0 {
            heap_sort(&mut keys[..partition_size], cmp);
            return;
        }
        depth_limit -= 1;
        let p = pick_pivot_and_partition(&mut keys[..partition_size], cmp);
        intro_sort(&mut keys[p + 1..partition_size], depth_limit, cmp);
        partition_size = p;
    }
}

#[inline]
fn swap_if_greater<T>(keys: &mut [T], cmp: &mut impl FnMut(&T, &T) -> i32, i: usize, j: usize) {
    if cmp(&keys[i], &keys[j]) > 0 {
        keys.swap(i, j);
    }
}

fn pick_pivot_and_partition<T>(keys: &mut [T], cmp: &mut impl FnMut(&T, &T) -> i32) -> usize {
    let hi = keys.len() - 1;
    let middle = hi >> 1;
    swap_if_greater(keys, cmp, 0, middle);
    swap_if_greater(keys, cmp, 0, hi);
    swap_if_greater(keys, cmp, middle, hi);
    keys.swap(middle, hi - 1);
    let piv = hi - 1;
    let (mut left, mut right) = (0usize, hi - 1);
    while left < right {
        loop {
            left += 1;
            if cmp(&keys[left], &keys[piv]) >= 0 {
                break;
            }
        }
        loop {
            right -= 1;
            if cmp(&keys[piv], &keys[right]) >= 0 {
                break;
            }
        }
        if left >= right {
            break;
        }
        keys.swap(left, right);
    }
    if left != hi - 1 {
        keys.swap(left, hi - 1);
    }
    left
}

fn heap_sort<T>(keys: &mut [T], cmp: &mut impl FnMut(&T, &T) -> i32) {
    let n = keys.len();
    let mut i = n >> 1;
    while i >= 1 {
        down_heap(keys, i, n, cmp);
        i -= 1;
    }
    let mut i = n;
    while i > 1 {
        keys.swap(0, i - 1);
        down_heap(keys, 1, i - 1, cmp);
        i -= 1;
    }
}

fn down_heap<T>(keys: &mut [T], mut i: usize, n: usize, cmp: &mut impl FnMut(&T, &T) -> i32) {
    while i <= n >> 1 {
        let mut child = 2 * i;
        if child < n && cmp(&keys[child - 1], &keys[child]) < 0 {
            child += 1;
        }
        if cmp(&keys[i - 1], &keys[child - 1]) >= 0 {
            break;
        }
        keys.swap(i - 1, child - 1);
        i = child;
    }
}

fn insertion_sort<T>(keys: &mut [T], cmp: &mut impl FnMut(&T, &T) -> i32) {
    let len = keys.len();
    for i in 0..len.saturating_sub(1) {
        let mut j = i as isize;
        while j >= 0 && cmp(&keys[j as usize + 1], &keys[j as usize]) < 0 {
            keys.swap(j as usize, j as usize + 1);
            j -= 1;
        }
    }
}
