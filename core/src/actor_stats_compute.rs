//! Part of `core/src/actor_stats.rs`: the per-frame compute pass that builds the actor label and metric text.
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of methods.
//! Invariant: the methods keep the same names, signatures and visibility as before the split.

#[allow(unused_imports)]
use super::*;

// ss[related telemetry.prometheus-metrics]
impl ActorStatsComputer {
    /// Computes the actor's statistics and updates the provided labels for visualization and metrics.
    ///
    /// This method processes the current CPU and workload utilization, accumulates data frames, and generates
    /// labels for DOT visualization and Prometheus metrics. It also determines the appropriate line color
    /// and width based on trigger conditions.
    ///
    /// # Arguments
    ///
    /// * `dot_label` - A mutable reference to the string that will hold the DOT label for visualization.
    /// * `tooltip` - A mutable reference to the string that will hold the hover tooltip text.
    /// * `metric_text` - A mutable reference to the string that will hold the Prometheus metrics text.
    /// * `mcpu_load` - The current CPU utilization and workload values.
    /// * `total_count_restarts` - The total number of times the actor has been restarted.
    /// * `bool_stop` - A boolean indicating whether the actor has stopped.
    /// * `bool_stalled` - A boolean indicating whether the actor is stalled.
    /// * `thread_info` - Optional thread information to include in the DOT label.
    /// * `dot_subtitle` - Optional extra line under the actor name in the DOT label only (not tooltip).
    /// * `accumulate` - When true, append this frame to rolling mCPU/load history; when false, refresh labels only.
    ///
    /// # Returns
    ///
    /// A tuple containing the line color and line width for visualization.
    #[allow(clippy::too_many_arguments)]
    // ss[related telemetry.prometheus-metrics]
    pub(crate) fn compute(
        &mut self,
        dot_label: &mut String,
        tooltip: &mut String,
        metric_text: &mut String,
        mcpu_load: Option<(u16, u16)>,
        total_count_restarts: u32,
        bool_stop: bool,
        is_quiet: bool,
        thread_info: Option<ThreadInfo>,
        dot_subtitle: Option<&str>,
        accumulate: bool,
    ) -> (&'static str, &'static str) {
        self.is_quiet = is_quiet;
        if accumulate {
            if let Some((mcpu, load)) = mcpu_load {
                self.accumulate_data_frame(mcpu, load);
            }
        }

        #[cfg(feature = "prometheus_metrics")]
        metric_text.clear();

        dot_label.clear(); // For this node we cache the same allocation.
        tooltip.clear();

        // --- TITLE (Dynamic & Static) ---
        // The title is displayed both in the visible node label and the hover tooltip.
        dot_label.push_str(self.ident.label.name);

        if let Some(suffix) = self.ident.label.suffix {
            dot_label.push(' ');
            dot_label.push_str(itoa::Buffer::new().format(suffix));
            dot_label.push('\n');
        } else {
            dot_label.push('\n');
        }

        tooltip.push_str(dot_label);
        tooltip.push('\n');

        if let Some(st) = dot_subtitle {
            if !st.is_empty() {
                append_escaped_dot_label_line(dot_label, st);
                dot_label.push('\n');
            }
        }

        // --- STATIC METADATA (Tooltip only) ---
        // These values are relatively static or metadata-heavy and are moved to the tooltip
        // to keep the visible graph clean.
        if let Some(thread) = thread_info {
            //new line for thread info
            //this could be better looking but will require unstable features today Oct 2024.
            let t = format!("{:?}", thread.thread_id);
            tooltip.push_str(&t);
            //rename this plus add switch.
            #[cfg(feature = "core_display")]
            {
                tooltip.push_str(" Core:");
                let t = format!("{:?}", thread.core);
                tooltip.push_str(&t);
            }
            tooltip.push('\n');
        }

        if self.window_bucket_in_bits != 0 {
            tooltip.push_str("Window ");
            tooltip.push_str(&self.time_label);
            tooltip.push('\n');
        }

        #[cfg(feature = "prometheus_metrics")]
        {
            metric_text.push_str("graph_node_restarts{");
            metric_text.push_str(&self.prometheus_labels);
            metric_text.push_str("} ");
            metric_text.push_str(itoa::Buffer::new().format(total_count_restarts));
            metric_text.push('\n');
        }
        //note: in the future we could "cache" the display for self.is_quiet nodes since we know they have not changed

        if bool_stop {
            tooltip.push_str("stopped\n");
        }

        // --- DYNAMIC ROLLING STATS (Visible Label & Tooltip) ---
        // Rolling statistics like mCPU and Load are considered dynamic and are shown
        // in both the visible label and the tooltip.
        let mut rolling_stats = String::new();

        let work_block = self
            .current_work
            .as_ref()
            .or_else(|| self.history_work.front());
        if let Some(current_work) = work_block {
            let config = ComputeLabelsConfig::actor_config(
                self,
                (1, 1),
                (1, 1),
                100,
                self.show_avg_work,
                self.show_min_work,
                self.show_max_work,
            );
            let labels = ComputeLabelsLabels {
                label: "load",
                unit: "%",
                _prometheus_labels: &self.prometheus_labels,
                int_only: true,
                fixed_digits: 0,
            };
            compute_labels(
                config,
                current_work,
                labels,
                &self.std_dev_work,
                &self.percentiles_work,
                metric_text,
                &mut rolling_stats,
            );
        }

        let mcpu_block = self
            .current_mcpu
            .as_ref()
            .or_else(|| self.history_mcpu.front());
        if let Some(current_mcpu) = mcpu_block {
            let config = ComputeLabelsConfig::actor_config(
                self,
                (1, 1),
                (1, 1),
                1024,
                self.show_avg_mcpu,
                self.show_min_mcpu,
                self.show_max_mcpu,
            );
            let labels = ComputeLabelsLabels {
                label: "mCPU",
                unit: "",
                _prometheus_labels: &self.prometheus_labels,
                int_only: true,
                fixed_digits: 0,
            };
            compute_labels(
                config,
                current_mcpu,
                labels,
                &self.std_dev_mcpu,
                &self.percentiles_mcpu,
                metric_text,
                &mut rolling_stats,
            );
        }

        if !rolling_stats.is_empty() {
            dot_label.push_str(&rolling_stats);

            tooltip.push_str("--- Stats ---\n");
            tooltip.push_str(&rolling_stats);
        }

        //only when we have a value and put it last
        if total_count_restarts > 0 {
            dot_label.push_str("Restarts: ");
            dot_label.push_str(itoa::Buffer::new().format(total_count_restarts));
        }

        let mut line_color = DOT_GREY;
        if !self.mcpu_trigger.is_empty() || !self.work_trigger.is_empty() {
            line_color = DOT_GREEN;
            if self.trigger_alert_level(&AlertColor::Yellow) {
                line_color = DOT_YELLOW;
            }
            if self.trigger_alert_level(&AlertColor::Orange) {
                line_color = DOT_ORANGE;
            }
            if self.trigger_alert_level(&AlertColor::Red) {
                line_color = DOT_RED;
            }
        }
        let line_width = crate::dot::NODE_PEN_WIDTH;

        //println!("input mcpu {} work {} line_color {} ", mcpu, work, line_color);

        (line_color, line_width)
    }
}
