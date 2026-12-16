use std::collections::VecDeque;

#[derive(Clone, Copy, Debug)]
pub struct AdaptiveConfig {
    pub enabled: bool,
    pub target_fps: f32,
    pub min_error_px: f32,
    pub max_error_px: f32,
    pub hysteresis_ms: f32,
    pub cooldown_sec: f32,
}

impl Default for AdaptiveConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            target_fps: 60.0,
            min_error_px: 0.75,
            max_error_px: 6.0,
            hysteresis_ms: 1.5,
            cooldown_sec: 0.75,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct FrameSample {
    pub cpu_ms: f32,
    pub gpu_ms: Option<f32>,
    pub visible_triangles: u64,
    pub visible_clusters: u32,
    pub draw_calls: u32,
}

pub struct AdaptiveController {
    config: AdaptiveConfig,
    samples: VecDeque<FrameSample>,
    current_error_px: f32,
    cooldown_remaining: f32,
    window_size: usize,
}

impl AdaptiveController {
    pub fn new(config: AdaptiveConfig) -> Self {
        Self {
            config,
            samples: VecDeque::with_capacity(120),
            current_error_px: 1.5_f32.clamp(config.min_error_px, config.max_error_px),
            cooldown_remaining: 0.0,
            window_size: 90,
        }
    }

    pub fn set_config(&mut self, config: AdaptiveConfig) {
        self.config = config;
        self.current_error_px = self
            .current_error_px
            .clamp(config.min_error_px, config.max_error_px);
    }

    pub fn current_error_px(&self) -> f32 {
        self.current_error_px
    }

    pub fn record_frame(&mut self, dt_sec: f32, sample: FrameSample) -> f32 {
        if self.samples.len() >= self.window_size {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);

        if !self.config.enabled || self.samples.len() < 15 {
            return self.current_error_px;
        }

        self.cooldown_remaining = (self.cooldown_remaining - dt_sec).max(0.0);
        if self.cooldown_remaining > 0.0 {
            return self.current_error_px;
        }

        let avg_cpu_ms: f32 =
            self.samples.iter().map(|s| s.cpu_ms).sum::<f32>() / self.samples.len() as f32;
        let target_ms = 1000.0 / self.config.target_fps.max(15.0);

        if avg_cpu_ms > target_ms + self.config.hysteresis_ms {
            // Frame budget exceeded -> relax detail (increase allowed pixel error)
            let next = (self.current_error_px * 1.15 + 0.1)
                .clamp(self.config.min_error_px, self.config.max_error_px);
            if (next - self.current_error_px).abs() > 1e-3 {
                self.current_error_px = next;
                self.cooldown_remaining = self.config.cooldown_sec;
            }
        } else if avg_cpu_ms < (target_ms - self.config.hysteresis_ms * 1.5).max(1.0) {
            // Headroom available -> tighten detail gradually
            let next = (self.current_error_px * 0.92 - 0.05)
                .clamp(self.config.min_error_px, self.config.max_error_px);
            if (next - self.current_error_px).abs() > 1e-3 {
                self.current_error_px = next;
                self.cooldown_remaining = self.config.cooldown_sec;
            }
        }

        self.current_error_px
    }

    pub fn average_fps(&self) -> f32 {
        if self.samples.is_empty() {
            return 0.0;
        }
        let avg_ms = self.samples.iter().map(|s| s.cpu_ms).sum::<f32>() / self.samples.len() as f32;
        if avg_ms > 0.001 {
            1000.0 / avg_ms
        } else {
            0.0
        }
    }

    pub fn one_percent_low_fps(&self) -> f32 {
        if self.samples.is_empty() {
            return 0.0;
        }
        let mut sorted: Vec<f32> = self.samples.iter().map(|s| s.cpu_ms).collect();
        sorted.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        let idx = (sorted.len() / 100).min(sorted.len() - 1);
        let p99_ms = sorted[idx];
        if p99_ms > 0.001 {
            1000.0 / p99_ms
        } else {
            0.0
        }
    }
}

#[derive(Clone, Debug)]
pub struct BenchmarkRecord {
    pub backend_label: String,
    pub avg_fps: f32,
    pub one_percent_low_fps: f32,
    pub avg_cpu_ms: f32,
    pub avg_gpu_ms: Option<f32>,
    pub original_triangles: u64,
    pub rendered_triangles_avg: u64,
    pub draw_calls_avg: u32,
    pub cpu_memory_bytes: usize,
    pub estimated_gpu_memory_bytes: usize,
    pub preprocess_time_ms: f64,
    pub gplus_file_bytes: usize,
    pub scene_load_ms: f64,
}

impl BenchmarkRecord {
    pub fn to_csv_header() -> &'static str {
        "backend,avg_fps,one_percent_low_fps,avg_cpu_ms,avg_gpu_ms_measured,original_triangles,rendered_triangles_avg,draw_calls_avg,cpu_memory_bytes,estimated_gpu_memory_bytes,preprocess_time_ms,gplus_file_bytes,scene_load_ms"
    }

    pub fn to_csv_row(&self) -> String {
        let gpu_str = self
            .avg_gpu_ms
            .map(|v| format!("{v:.3}"))
            .unwrap_or_else(|| "unavailable".to_string());
        format!(
            "{},{:.2},{:.2},{:.3},{},{},{},{},{},{},{:.2},{},{:.2}",
            self.backend_label,
            self.avg_fps,
            self.one_percent_low_fps,
            self.avg_cpu_ms,
            gpu_str,
            self.original_triangles,
            self.rendered_triangles_avg,
            self.draw_calls_avg,
            self.cpu_memory_bytes,
            self.estimated_gpu_memory_bytes,
            self.preprocess_time_ms,
            self.gplus_file_bytes,
            self.scene_load_ms
        )
    }

    pub fn to_json(&self) -> String {
        let gpu_json = self
            .avg_gpu_ms
            .map(|v| format!("{v:.3}"))
            .unwrap_or_else(|| "null".to_string());
        format!(
            concat!(
                "{{\n",
                "  \"backend\": \"{}\",\n",
                "  \"measured\": {{\n",
                "    \"avg_fps\": {:.2},\n",
                "    \"one_percent_low_fps\": {:.2},\n",
                "    \"avg_cpu_ms\": {:.3},\n",
                "    \"avg_gpu_ms\": {},\n",
                "    \"original_triangles\": {},\n",
                "    \"rendered_triangles_avg\": {},\n",
                "    \"draw_calls_avg\": {},\n",
                "    \"cpu_memory_bytes\": {},\n",
                "    \"preprocess_time_ms\": {:.2},\n",
                "    \"gplus_file_bytes\": {},\n",
                "    \"scene_load_ms\": {:.2}\n",
                "  }},\n",
                "  \"estimated\": {{\n",
                "    \"gpu_memory_bytes\": {}\n",
                "  }}\n",
                "}}"
            ),
            self.backend_label,
            self.avg_fps,
            self.one_percent_low_fps,
            self.avg_cpu_ms,
            gpu_json,
            self.original_triangles,
            self.rendered_triangles_avg,
            self.draw_calls_avg,
            self.cpu_memory_bytes,
            self.preprocess_time_ms,
            self.gplus_file_bytes,
            self.scene_load_ms,
            self.estimated_gpu_memory_bytes
        )
    }
}
