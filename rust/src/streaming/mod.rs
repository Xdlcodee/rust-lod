use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryBudgetPreset {
    Low128Mb,
    Balanced256Mb,
    High512Mb,
    Ultra1Gb,
    Custom,
    Automatic,
}

impl MemoryBudgetPreset {
    pub fn budget_bytes(self, custom_mb: usize) -> usize {
        match self {
            Self::Low128Mb => 128 * 1024 * 1024,
            Self::Balanced256Mb => 256 * 1024 * 1024,
            Self::High512Mb => 512 * 1024 * 1024,
            Self::Ultra1Gb => 1024 * 1024 * 1024,
            Self::Custom => custom_mb.max(16) * 1024 * 1024,
            Self::Automatic => 256 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GeometryPage {
    pub page_id: u32,
    pub is_root_fallback: bool,
    pub byte_size: usize,
    pub last_used_frame: u64,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct StreamingStats {
    pub resident_pages: usize,
    pub resident_bytes: usize,
    pub budget_bytes: usize,
    pub pending_requests: usize,
    pub evictions_total: u64,
    pub loads_total: u64,
}

/// LRU Geometry Page Stream Manager.
/// Invariant: `is_root_fallback` pages are NEVER evicted so visible regions always have coarse geometry.
pub struct StreamPageManager {
    budget_bytes: usize,
    resident_bytes: usize,
    pages: HashMap<u32, GeometryPage>,
    pending_queue: VecDeque<u32>,
    pending_set: HashSet<u32>,
    evictions_total: u64,
    loads_total: u64,
}

impl StreamPageManager {
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            budget_bytes: budget_bytes.max(1024),
            resident_bytes: 0,
            pages: HashMap::new(),
            pending_queue: VecDeque::new(),
            pending_set: HashSet::new(),
            evictions_total: 0,
            loads_total: 0,
        }
    }

    pub fn set_budget_bytes(&mut self, budget_bytes: usize) {
        self.budget_bytes = budget_bytes.max(1024);
        self.evict_to_budget(0);
    }

    pub fn is_resident(&self, page_id: u32) -> bool {
        self.pages.contains_key(&page_id)
    }

    pub fn touch_page(&mut self, page_id: u32, frame: u64) -> bool {
        if let Some(page) = self.pages.get_mut(&page_id) {
            page.last_used_frame = frame;
            true
        } else {
            self.request_page(page_id);
            false
        }
    }

    pub fn request_page(&mut self, page_id: u32) {
        if !self.pages.contains_key(&page_id) && self.pending_set.insert(page_id) {
            self.pending_queue.push_back(page_id);
        }
    }

    pub fn pop_pending_batch(&mut self, max_count: usize) -> Vec<u32> {
        let mut out = Vec::new();
        while out.len() < max_count {
            if let Some(pid) = self.pending_queue.pop_front() {
                self.pending_set.remove(&pid);
                out.push(pid);
            } else {
                break;
            }
        }
        out
    }

    pub fn install_page(&mut self, page: GeometryPage) {
        let incoming_size = page.byte_size.max(page.data.len());
        if let Some(prev) = self.pages.remove(&page.page_id) {
            self.resident_bytes = self.resident_bytes.saturating_sub(prev.byte_size);
        }
        if !page.is_root_fallback {
            self.evict_to_budget(incoming_size);
        }
        let pid = page.page_id;
        let stored = GeometryPage {
            byte_size: incoming_size,
            ..page
        };
        self.resident_bytes += incoming_size;
        self.pages.insert(pid, stored);
        self.pending_set.remove(&pid);
        self.loads_total += 1;
    }

    fn evict_to_budget(&mut self, incoming_bytes: usize) {
        while self.resident_bytes + incoming_bytes > self.budget_bytes {
            // Find least-recently-used non-root page
            let victim = self
                .pages
                .values()
                .filter(|p| !p.is_root_fallback)
                .min_by_key(|p| p.last_used_frame)
                .map(|p| p.page_id);

            let Some(victim_id) = victim else {
                break;
            };
            if let Some(removed) = self.pages.remove(&victim_id) {
                self.resident_bytes = self.resident_bytes.saturating_sub(removed.byte_size);
                self.evictions_total += 1;
            }
        }
    }

    pub fn stats(&self) -> StreamingStats {
        StreamingStats {
            resident_pages: self.pages.len(),
            resident_bytes: self.resident_bytes,
            budget_bytes: self.budget_bytes,
            pending_requests: self.pending_queue.len(),
            evictions_total: self.evictions_total,
            loads_total: self.loads_total,
        }
    }
}
