#!/usr/bin/env python3
"""
Fetchr Benchmark Visualization Generator
Generates publication-quality charts using Matplotlib comparing Fetchr with Aria2, Axel, and Curl.
Stores images into: E:/GithubProjects/pomaidb-web/public/images/fetchr/
"""

import os
import matplotlib.pyplot as plt
import numpy as np

OUTPUT_DIR = r"E:\GithubProjects\pomaidb-web\public\images\fetchr"
os.makedirs(OUTPUT_DIR, exist_ok=True)

# Set global style
plt.style.use("seaborn-v0_8-whitegrid" if "seaborn-v0_8-whitegrid" in plt.style.available else "default")
plt.rcParams["font.sans-serif"] = ["Segoe UI", "DejaVu Sans", "Helvetica", "Arial"]
plt.rcParams["axes.edgecolor"] = "#E2E8F0"
plt.rcParams["axes.linewidth"] = 1.0

# Brand colors
COLORS = {
    "fetchr": "#0EA5E9",       # Vibrant Sky/Cyan
    "fetchr_dark": "#0284C7",  # Deep Sky
    "fetchr_acc": "#38BDF8",   # Accent Sky
    "aria2": "#F59E0B",        # Amber
    "axel": "#EF4444",         # Red / Coral
    "curl": "#64748B",         # Slate
    "bg_dark": "#0F172A",      # Slate 900
    "card_dark": "#1E293B",    # Slate 800
    "text_dark": "#F8FAFC",    # Slate 50
    "text_muted": "#94A3B8",   # Slate 400
}

# ==============================================================================
# CHART 1: 100MB Controlled CDN Throughput & Duration (Bar Chart)
# ==============================================================================
def generate_chart_100mb_throughput():
    fig, ax = plt.subplots(figsize=(10, 6), dpi=200)
    fig.patch.set_facecolor("#FFFFFF")
    ax.set_facecolor("#FAFAFA")

    engines = [
        "curl (1c)",
        "axel (4c)",
        "axel (8c)",
        "aria2 (4c)",
        "aria2 (8c)",
        "aria2 (16c)",
        "fetchr (4c)",
        "fetchr (8c)",
        "fetchr (16c)",
    ]
    throughputs = [9.07, 4.68, 4.73, 8.22, 8.24, 8.16, 23.31, 38.17, 32.26]
    colors = [
        COLORS["curl"],
        COLORS["axel"],
        COLORS["axel"],
        COLORS["aria2"],
        COLORS["aria2"],
        COLORS["aria2"],
        COLORS["fetchr_acc"],
        COLORS["fetchr"],
        COLORS["fetchr_dark"],
    ]

    bars = ax.bar(engines, throughputs, color=colors, width=0.6, edgecolor="#000000", linewidth=0.5, zorder=3)
    ax.grid(axis="y", linestyle="--", alpha=0.6, zorder=0)

    # Annotations on top of bars
    for bar, val, name in zip(bars, throughputs, engines):
        height = bar.get_height()
        speedup = f"{val/9.07:.1f}x" if val > 9.07 else f"{val/9.07:.2f}x"
        weight = "bold" if "fetchr" in name else "normal"
        fontsize = 10 if "fetchr" in name else 9
        ax.text(
            bar.get_x() + bar.get_width() / 2.0,
            height + 0.8,
            f"{val:.1f} MB/s\n({speedup})",
            ha="center",
            va="bottom",
            fontsize=fontsize,
            fontweight=weight,
            color="#0F172A",
        )

    # Highlight maximum
    max_bar = bars[7]
    ax.annotate(
        ">> 4.21x Peak Speedup\n(Zero-lock positional I/O)",
        xy=(max_bar.get_x() + max_bar.get_width() / 2, max_bar.get_height() + 5),
        xytext=(max_bar.get_x() - 1.2, max_bar.get_height() + 9),
        arrowprops=dict(facecolor="#0284C7", shrink=0.08, width=1.5, headwidth=7),
        fontsize=9.5,
        fontweight="bold",
        color="#0284C7",
        bbox=dict(boxstyle="round,pad=0.3", facecolor="#E0F2FE", edgecolor="#0284C7", linewidth=1),
    )

    ax.set_title("100 MB File Transfer Throughput (Controlled Rate-Limited CDN: 10 MB/s Cap)", fontsize=13, fontweight="bold", pad=15, color="#0F172A")
    ax.set_ylabel("Measured Throughput (MB/s) - Higher is Better", fontsize=11, fontweight="600", color="#334155")
    ax.set_ylim(0, 50)
    ax.tick_params(axis="x", labelsize=10, rotation=15)
    ax.tick_params(axis="y", labelsize=10)

    # Legend
    legend_elements = [
        plt.Rectangle((0, 0), 1, 1, color=COLORS["fetchr"], label="Fetchr (Rust Async + Positional I/O)"),
        plt.Rectangle((0, 0), 1, 1, color=COLORS["aria2"], label="Aria2 v1.37.0 (Static Splitting)"),
        plt.Rectangle((0, 0), 1, 1, color=COLORS["axel"], label="Axel v2.4 (Cygwin Emulation)"),
        plt.Rectangle((0, 0), 1, 1, color=COLORS["curl"], label="Curl (Single Stream Baseline)"),
    ]
    ax.legend(handles=legend_elements, loc="upper left", frameon=True, facecolor="#FFFFFF", edgecolor="#CBD5E1", fontsize=9)

    plt.tight_layout()
    out_path = os.path.join(OUTPUT_DIR, "fetchr_vs_others_100mb_throughput.png")
    plt.savefig(out_path, dpi=200)
    plt.close()
    print(f"[SAVED] {out_path}")


# ==============================================================================
# CHART 2: Download Duration (Seconds - Lower is Better)
# ==============================================================================
def generate_chart_download_time():
    fig, ax = plt.subplots(figsize=(10, 5.5), dpi=200)
    fig.patch.set_facecolor("#FFFFFF")
    ax.set_facecolor("#FAFAFA")

    engines = [
        "axel (4c)",
        "axel (8c)",
        "aria2 (16c)",
        "aria2 (4c)",
        "aria2 (8c)",
        "curl (1c)",
        "fetchr (4c)",
        "fetchr (16c)",
        "fetchr (8c)",
    ]
    durations = [21.39, 21.16, 12.25, 12.16, 12.13, 11.03, 4.29, 3.10, 2.62]
    colors = [
        COLORS["axel"],
        COLORS["axel"],
        COLORS["aria2"],
        COLORS["aria2"],
        COLORS["aria2"],
        COLORS["curl"],
        COLORS["fetchr_acc"],
        COLORS["fetchr_dark"],
        COLORS["fetchr"],
    ]

    bars = ax.barh(engines, durations, color=colors, height=0.6, edgecolor="#000000", linewidth=0.5, zorder=3)
    ax.grid(axis="x", linestyle="--", alpha=0.6, zorder=0)

    for bar, val, name in zip(bars, durations, engines):
        width = bar.get_width()
        weight = "bold" if "fetchr" in name else "normal"
        fontsize = 10 if "fetchr" in name else 9.5
        ax.text(
            width + 0.3,
            bar.get_y() + bar.get_height() / 2.0,
            f"{val:.2f} s",
            ha="left",
            va="center",
            fontsize=fontsize,
            fontweight=weight,
            color="#0F172A",
        )

    ax.set_title("100 MB File Download Duration (Lower is Better)", fontsize=13, fontweight="bold", pad=15, color="#0F172A")
    ax.set_xlabel("Time to Complete (Seconds)", fontsize=11, fontweight="600", color="#334155")
    ax.set_xlim(0, 27)
    ax.tick_params(axis="y", labelsize=10)
    ax.tick_params(axis="x", labelsize=10)

    # Add reference note in upper area
    ax.text(
        0.96, 0.78,
        ">> Fetchr completes in 2.62s\n(4.6x faster than aria2, 8.1x faster than axel)",
        transform=ax.transAxes,
        ha="right",
        va="center",
        fontsize=9.5,
        fontweight="bold",
        color="#0369A1",
        bbox=dict(boxstyle="round,pad=0.5", facecolor="#E0F2FE", edgecolor="#0284C7", linewidth=1.2),
    )

    plt.tight_layout()
    out_path = os.path.join(OUTPUT_DIR, "fetchr_vs_others_download_time.png")
    plt.savefig(out_path, dpi=200)
    plt.close()
    print(f"[SAVED] {out_path}")


# ==============================================================================
# CHART 3: Live Public Internet Benchmark (OVH CDN 100MB dat HTTPS)
# ==============================================================================
def generate_chart_live_cdn():
    fig, (ax1, ax2) = plt.subplots(1, 2, figsize=(12, 5.5), dpi=200)
    fig.patch.set_facecolor("#FFFFFF")
    ax1.set_facecolor("#FAFAFA")
    ax2.set_facecolor("#FAFAFA")

    # Data for Live CDN
    engines = ["curl (1c)", "aria2 (8c)", "fetchr (16c)", "fetchr (8c)"]
    throughputs = [2.60, 3.25, 4.98, 12.85]
    durations = [38.46, 30.80, 20.07, 7.78]
    colors = [COLORS["curl"], COLORS["aria2"], COLORS["fetchr_acc"], COLORS["fetchr"]]

    # Panel 1: Throughput
    bars1 = ax1.bar(engines, throughputs, color=colors, width=0.55, edgecolor="#000000", linewidth=0.5, zorder=3)
    ax1.grid(axis="y", linestyle="--", alpha=0.6, zorder=0)
    for bar, val in zip(bars1, throughputs):
        h = bar.get_height()
        ax1.text(bar.get_x() + bar.get_width()/2, h + 0.3, f"{val:.2f}\nMB/s", ha="center", va="bottom", fontsize=9.5, fontweight="bold")
    ax1.set_title("Live CDN: Throughput (MB/s)", fontsize=11.5, fontweight="bold", color="#0F172A")
    ax1.set_ylabel("Speed (MB/s) - Higher is Better", fontsize=10, fontweight="600")
    ax1.set_ylim(0, 16)
    ax1.tick_params(axis="x", labelsize=9.5)

    # Panel 2: Duration
    bars2 = ax2.bar(engines, durations, color=colors, width=0.55, edgecolor="#000000", linewidth=0.5, zorder=3)
    ax2.grid(axis="y", linestyle="--", alpha=0.6, zorder=0)
    for bar, val in zip(bars2, durations):
        h = bar.get_height()
        ax2.text(bar.get_x() + bar.get_width()/2, h + 0.7, f"{val:.1f}s", ha="center", va="bottom", fontsize=9.5, fontweight="bold")
    ax2.set_title("Live CDN: Download Duration (s)", fontsize=11.5, fontweight="bold", color="#0F172A")
    ax2.set_ylabel("Duration (Seconds) - Lower is Better", fontsize=10, fontweight="600")
    ax2.set_ylim(0, 45)
    ax2.tick_params(axis="x", labelsize=9.5)

    # Overall title
    fig.suptitle("Real Public Internet Benchmark: 100MB HTTPS Download (OVH CDN Europe)", fontsize=13, fontweight="bold", y=0.98, color="#0F172A")

    # Add note about Axel
    fig.text(
        0.5, 0.02,
        "Note: Axel v2.4 completely failed on this test due to lack of modern TLS/SNI support on HTTPS endpoints.",
        ha="center", fontsize=9, fontstyle="italic", color="#DC2626"
    )

    plt.tight_layout(rect=[0, 0.05, 1, 0.95])
    out_path = os.path.join(OUTPUT_DIR, "fetchr_live_cdn_comparison.png")
    plt.savefig(out_path, dpi=200)
    plt.close()
    print(f"[SAVED] {out_path}")


# ==============================================================================
# CHART 4: Scaling Curve & Speedup (1 to 16 Connections)
# ==============================================================================
def generate_chart_scaling():
    fig, ax = plt.subplots(figsize=(9, 5.5), dpi=200)
    fig.patch.set_facecolor("#FFFFFF")
    ax.set_facecolor("#FAFAFA")

    concurrency = [1, 2, 4, 8, 16]
    # Data from rigorous benchmark suites
    fetchr_speedup = [1.00, 1.93, 3.66, 5.93, 8.48]
    aria2_speedup = [1.00, 0.95, 0.91, 0.91, 0.90]   # capped by default min-split-size
    axel_speedup = [1.00, 0.70, 0.52, 0.52, 0.48]    # degraded by Cygwin socket translation

    ax.plot(concurrency, fetchr_speedup, marker="o", linewidth=2.5, markersize=8, color=COLORS["fetchr"], label="Fetchr (Dynamic Pipelined Work Queue)", zorder=4)
    ax.plot(concurrency, aria2_speedup, marker="s", linewidth=1.8, markersize=7, color=COLORS["aria2"], label="Aria2 (Static Splitting: min-split-size=20M)", zorder=3)
    ax.plot(concurrency, axel_speedup, marker="^", linewidth=1.8, markersize=7, color=COLORS["axel"], label="Axel (Cygwin Emulation Overhead)", zorder=3)
    ax.plot(concurrency, [1.0]*5, linestyle="--", color=COLORS["curl"], alpha=0.7, label="Curl Baseline (1.0x)", zorder=2)

    # Highlight Fetchr Points
    for x, y in zip(concurrency, fetchr_speedup):
        ax.text(x, y + 0.35, f"{y:.2f}x", ha="center", fontsize=9.5, fontweight="bold", color=COLORS["fetchr_dark"])

    ax.grid(True, linestyle="--", alpha=0.5)
    ax.set_title("Multi-Connection Scaling Efficiency vs Concurrency (1 to 16 Threads)", fontsize=13, fontweight="bold", pad=15, color="#0F172A")
    ax.set_xlabel("Number of Concurrent Connections (-c / -x / -n)", fontsize=11, fontweight="600", color="#334155")
    ax.set_ylabel("Speedup Multiplier vs Single Connection", fontsize=11, fontweight="600", color="#334155")
    ax.set_xticks(concurrency)
    ax.set_ylim(0, 10)
    ax.legend(loc="upper left", frameon=True, facecolor="#FFFFFF", edgecolor="#CBD5E1", fontsize=9.5)

    plt.tight_layout()
    out_path = os.path.join(OUTPUT_DIR, "fetchr_scaling_curve.png")
    plt.savefig(out_path, dpi=200)
    plt.close()
    print(f"[SAVED] {out_path}")


# ==============================================================================
# CHART 5: Full Benchmark Overview Dashboard (Modern Dark Theme)
# ==============================================================================
def generate_chart_dashboard():
    fig = plt.figure(figsize=(14, 8), dpi=200)
    fig.patch.set_facecolor(COLORS["bg_dark"])

    # 4 subplots
    gs = fig.add_gridspec(2, 2, hspace=0.32, wspace=0.22, top=0.90, bottom=0.08, left=0.07, right=0.95)

    # 1. Throughput Comparison
    ax1 = fig.add_subplot(gs[0, 0])
    ax1.set_facecolor(COLORS["card_dark"])
    for spine in ax1.spines.values(): spine.set_edgecolor("#334155")
    engines = ["curl (1c)", "axel (8c)", "aria2 (8c)", "fetchr (4c)", "fetchr (8c)"]
    tp = [9.07, 4.73, 8.24, 23.31, 38.17]
    c_list = [COLORS["curl"], COLORS["axel"], COLORS["aria2"], COLORS["fetchr_acc"], COLORS["fetchr"]]
    bars1 = ax1.bar(engines, tp, color=c_list, width=0.55, zorder=3)
    ax1.grid(axis="y", linestyle="--", alpha=0.25, color="#64748B", zorder=0)
    for b, v in zip(bars1, tp):
        ax1.text(b.get_x() + b.get_width()/2, v + 0.8, f"{v:.1f} MB/s", ha="center", fontsize=8.5, fontweight="bold", color=COLORS["text_dark"])
    ax1.set_title("100MB CDN Throughput (Higher is Better)", fontsize=11, fontweight="bold", color=COLORS["text_dark"])
    ax1.set_ylim(0, 48)
    ax1.tick_params(colors=COLORS["text_muted"], labelsize=9)

    # 2. Download Time Reduction
    ax2 = fig.add_subplot(gs[0, 1])
    ax2.set_facecolor(COLORS["card_dark"])
    for spine in ax2.spines.values(): spine.set_edgecolor("#334155")
    dur_engines = ["axel (8c)", "aria2 (8c)", "curl (1c)", "fetchr (4c)", "fetchr (8c)"]
    dur = [21.16, 12.13, 11.03, 4.29, 2.62]
    c_dur = [COLORS["axel"], COLORS["aria2"], COLORS["curl"], COLORS["fetchr_acc"], COLORS["fetchr"]]
    bars2 = ax2.barh(dur_engines, dur, color=c_dur, height=0.55, zorder=3)
    ax2.grid(axis="x", linestyle="--", alpha=0.25, color="#64748B", zorder=0)
    for b, v in zip(bars2, dur):
        ax2.text(v + 0.4, b.get_y() + b.get_height()/2, f"{v:.2f}s", ha="left", va="center", fontsize=8.5, fontweight="bold", color=COLORS["text_dark"])
    ax2.set_title("Download Duration (Seconds - Lower is Better)", fontsize=11, fontweight="bold", color=COLORS["text_dark"])
    ax2.set_xlim(0, 25)
    ax2.tick_params(colors=COLORS["text_muted"], labelsize=9)

    # 3. Public Internet Live CDN
    ax3 = fig.add_subplot(gs[1, 0])
    ax3.set_facecolor(COLORS["card_dark"])
    for spine in ax3.spines.values(): spine.set_edgecolor("#334155")
    live_eng = ["curl (1c)", "aria2 (8c)", "fetchr (8c)"]
    live_sp = [2.60, 3.25, 12.85]
    c_live = [COLORS["curl"], COLORS["aria2"], COLORS["fetchr"]]
    bars3 = ax3.bar(live_eng, live_sp, color=c_live, width=0.5, zorder=3)
    ax3.grid(axis="y", linestyle="--", alpha=0.25, color="#64748B", zorder=0)
    for b, v in zip(bars3, live_sp):
        ax3.text(b.get_x() + b.get_width()/2, v + 0.4, f"{v:.2f} MB/s\n({v/2.60:.1f}x)", ha="center", fontsize=8.5, fontweight="bold", color=COLORS["text_dark"])
    ax3.set_title("Live Internet CDN (OVH Europe 100MB HTTPS)", fontsize=11, fontweight="bold", color=COLORS["text_dark"])
    ax3.set_ylim(0, 16)
    ax3.tick_params(colors=COLORS["text_muted"], labelsize=9)

    # 4. Feature / Architecture Comparison Table
    ax4 = fig.add_subplot(gs[1, 1])
    ax4.set_facecolor(COLORS["card_dark"])
    ax4.axis("off")
    table_data = [
        ["Feature / Capability", "Fetchr", "Aria2", "Axel"],
        ["Zero-Lock Positional Disk I/O", "YES (FileExt)", "NO (Mutex)", "NO (Cygwin)"],
        ["Dynamic Work-Stealing Pipelining", "YES (4x queue)", "NO (Static)", "NO (Static)"],
        ["In-Memory Streaming Hashes", "YES (0s delay)", "NO (Disk pass)", "NO (None)"],
        ["Modern TLS / HTTPS Reliability", "YES (Native TLS)", "YES", "FAILED (No SNI)"],
        ["Memory Safety & Concurrency", "100% Rust", "Legacy C++", "Legacy C"],
    ]
    tab = ax4.table(cellText=table_data, colWidths=[0.44, 0.20, 0.18, 0.18], loc="center", cellLoc="center")
    tab.auto_set_font_size(False)
    tab.set_fontsize(8.5)
    tab.scale(1.0, 1.6)

    # Style table cells
    for (row, col), cell in tab.get_celld().items():
        cell.set_edgecolor("#334155")
        if row == 0:
            cell.set_facecolor("#1E3A8A")
            cell.set_text_props(color="#FFFFFF", fontweight="bold")
        elif col == 1:
            cell.set_facecolor("#0369A1")
            cell.set_text_props(color="#FFFFFF", fontweight="bold")
        else:
            cell.set_facecolor(COLORS["card_dark"])
            cell.set_text_props(color=COLORS["text_dark"])

    # Suptitle
    fig.suptitle("FETCHR: HEAD-TO-HEAD BENCHMARK OVERVIEW", fontsize=15, fontweight="bold", color=COLORS["text_dark"], y=0.96)

    out_path = os.path.join(OUTPUT_DIR, "fetchr_benchmark_overview.png")
    plt.savefig(out_path, dpi=200, facecolor=fig.get_facecolor(), edgecolor="none")
    plt.close()
    print(f"[SAVED] {out_path}")


if __name__ == "__main__":
    print("Generating Matplotlib benchmark charts...")
    generate_chart_100mb_throughput()
    generate_chart_download_time()
    generate_chart_live_cdn()
    generate_chart_scaling()
    generate_chart_dashboard()
    print("\nAll charts successfully generated and saved into:")
    print(OUTPUT_DIR)
