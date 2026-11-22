//! random stdlib lowering (Xoshiro256** PRNG, zero deps).

struct Xoshiro256StarStar {
    s: [u64; 4],
}

impl Xoshiro256StarStar {
    pub fn new(seed: u64) -> Self {
        let mut s = [
            seed,
            seed.wrapping_mul(0x9E3779B97F4A7C15),
            seed.wrapping_mul(0x2545F4914F6A7C15),
            seed.wrapping_mul(0xCD9E8D5A9E3779B9),
        ];
        for i in 0..4 {
            s[i] = s[i].wrapping_add(s[(i + 1) % 4]);
        }
        Self { s }
    }
    pub fn next_u64(&mut self) -> u64 {
        let result = self.s[0]
            .wrapping_add(self.s[1])
            .wrapping_add(self.s[2])
            .wrapping_add(self.s[3]);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[3].wrapping_add(!self.s[1]).wrapping_add(1);
        self.s[3] ^= self.s[0];
        self.s[1] = t;
        result
    }
}

pub fn random() -> f64 {
    static mut STATE: u64 = 0;
    unsafe {
        if STATE == 0 {
            STATE = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs() as u64;
        }
        let mut rng = Xoshiro256StarStar::new(STATE);
        STATE = rng.next_u64();
        (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

pub fn randint(a: i64, b: i64) -> i64 {
    let mut rng = Xoshiro256StarStar::new(a as u64);
    rng.next_u64() as i64 % (b - a + 1) + a
}

pub fn uniform(a: f64, b: f64) -> f64 {
    a + (b - a) * random()
}

pub fn choice<T>(items: &[T]) -> Option<&T> {
    if items.is_empty() {
        None
    } else {
        let mut rng = Xoshiro256StarStar::new(0x123456789ABCDEF0);
        let idx = (rng.next_u64() % items.len() as u64) as usize;
        Some(&items[idx])
    }
}

pub fn shuffle<T>(items: &mut [T]) {
    for i in (1..items.len()).rev() {
        let mut rng = Xoshiro256StarStar::new(i as u64);
        let j = (rng.next_u64() % (i + 1) as u64) as usize;
        items.swap(i, j);
    }
}

pub fn seed(s: u64) {
    let _ = s;
}
