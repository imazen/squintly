// Separate HDR display qualification gate (docs/HDR-FEASIBILITY.md &
// docs/STUDY_READINESS_2026-09-15.md §3).
//
// `matchMedia('(dynamic-range: high)')` alone is a browser capability hint,
// never proof of native HDR display. Serving PQ16 stimuli to an SDR screen
// measures the browser's tone mapper rather than encoder distortion, so SDR
// devices are strictly blocked here (and refused server-side with HTTP 403).

export interface HdrCapabilities {
  dynamicRangeHigh: boolean;
  colorGamut: 'rec2020' | 'p3' | 'srgb' | 'unknown';
  colorDepth: number;
  pixelDepth: number;
  devicePixelRatio: number;
  viewportScale: number;
  hdrHardwareCapable: boolean;
}

export interface HdrQualificationResult {
  qualified: true;
  receiptJson: string;
}

export function probeHdrCapabilities(): HdrCapabilities {
  const dynamicRangeHigh = matchMedia('(dynamic-range: high)').matches;
  const colorGamut = (['rec2020', 'p3', 'srgb'] as const).find((g) =>
    matchMedia(`(color-gamut: ${g})`).matches,
  ) ?? 'unknown';
  const colorDepth = screen.colorDepth ?? 24;
  const pixelDepth = screen.pixelDepth ?? colorDepth;
  const devicePixelRatio = window.devicePixelRatio ?? 1;
  const viewportScale = window.visualViewport?.scale ?? 1;
  const hdrHardwareCapable =
    dynamicRangeHigh && (colorGamut === 'p3' || colorGamut === 'rec2020');
  return {
    dynamicRangeHigh,
    colorGamut,
    colorDepth,
    pixelDepth,
    devicePixelRatio,
    viewportScale,
    hdrHardwareCapable,
  };
}

function escapeHtml(s: string): string {
  return s.replace(
    /[&<>"']/g,
    (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]!,
  );
}

/**
 * Run the pre-session HDR display qualification gate.
 *
 * Returns a qualification receipt ONLY if the display passes hardware checks
 * AND the observer confirms the viewing conditions. On SDR displays this screen
 * explains why HDR trials are blocked and returns `null`.
 */
export function runHdrQualification(
  root: HTMLElement,
  studyLabel: string,
): Promise<HdrQualificationResult | null> {
  const caps = probeHdrCapabilities();
  return new Promise((resolve) => {
    if (!caps.hdrHardwareCapable) {
      root.innerHTML = `
        <div class="screen hdr-gate" data-screen="hdr-gate" data-hdr-capable="no">
          <h1>HDR display required</h1>
          <p><strong>${escapeHtml(studyLabel)}</strong> displays native 16-bit ST 2084 PQ
            stimuli. Your current browser/display reports <code>dynamic-range: ${
              caps.dynamicRangeHigh ? 'high' : 'standard'
            }</code> and <code>color-gamut: ${escapeHtml(caps.colorGamut)}</code>.</p>
          <p class="muted">Showing HDR stimuli on an SDR display forces browser tone-mapping,
            which confounds compression distortion. To protect the data, HDR trials cannot be
            started on this screen.</p>
          <div class="hdr-check-grid">
            <div><span>Dynamic range</span><strong class="${
              caps.dynamicRangeHigh ? 'ok' : 'warn-cell'
            }">${caps.dynamicRangeHigh ? 'high' : 'standard (SDR)'}</strong></div>
            <div><span>Color gamut</span><strong class="${
              caps.colorGamut === 'p3' || caps.colorGamut === 'rec2020' ? 'ok' : 'warn-cell'
            }">${escapeHtml(caps.colorGamut)}</strong></div>
            <div><span>Color depth</span><strong>${caps.colorDepth}-bit</strong></div>
            <div><span>Viewport scale</span><strong>${caps.viewportScale.toFixed(2)}×</strong></div>
          </div>
          <div class="choice-row">
            <button id="hdr-switch-sdr" class="primary">Choose an SDR study</button>
          </div>
        </div>
      `;
      root.querySelector<HTMLButtonElement>('#hdr-switch-sdr')!.addEventListener('click', () => {
        resolve(null);
      });
      return;
    }

    const scaleOk = Math.abs(caps.viewportScale - 1) < 0.02;
    root.innerHTML = `
      <div class="screen hdr-gate" data-screen="hdr-gate" data-hdr-capable="yes">
        <h1>HDR display qualification</h1>
        <p><strong>${escapeHtml(studyLabel)}</strong> requires a qualified HDR display path.
          Browser media queries alone are only a capability hint — confirm the conditions below
          before viewing PQ16 stimuli.</p>
        <div class="hdr-check-grid">
          <div><span>Dynamic range</span><strong class="ok">high</strong></div>
          <div><span>Color gamut</span><strong class="ok">${escapeHtml(caps.colorGamut)}</strong></div>
          <div><span>Color depth</span><strong>${caps.colorDepth}-bit</strong></div>
          <div><span>Browser zoom</span><strong class="${scaleOk ? 'ok' : 'warn-cell'}">${
            scaleOk ? '1.00× (1:1)' : `${caps.viewportScale.toFixed(2)}× — reset page zoom`
          }</strong></div>
        </div>
        <fieldset class="debrief-reasons hdr-checklist">
          <label class="debrief-reason">
            <input type="checkbox" id="hdr-c1" />
            <span>OS / display HDR mode is enabled at stable indoor brightness (not Low Power / Night Shift / True Tone).</span>
          </label>
          <label class="debrief-reason">
            <input type="checkbox" id="hdr-c2" />
            <span>Browser page zoom is 100% (1:1 device pixels; use Squintly’s 1×/2×/4× controls instead).</span>
          </label>
          <label class="debrief-reason">
            <input type="checkbox" id="hdr-c3" />
            <span>I understand HDR trials are graded separately from SDR and will pause if brightness shifts.</span>
          </label>
        </fieldset>
        <div class="choice-row">
          <button id="hdr-cancel" class="secondary">Switch to SDR study</button>
          <button id="hdr-confirm" class="primary" disabled>Start HDR study</button>
        </div>
      </div>
    `;
    const checks = ['#hdr-c1', '#hdr-c2', '#hdr-c3'].map(
      (sel) => root.querySelector<HTMLInputElement>(sel)!,
    );
    const confirmBtn = root.querySelector<HTMLButtonElement>('#hdr-confirm')!;
    const sync = () => {
      confirmBtn.disabled = !scaleOk || !checks.every((c) => c.checked);
    };
    checks.forEach((c) => c.addEventListener('change', sync));
    root.querySelector<HTMLButtonElement>('#hdr-cancel')!.addEventListener('click', () => {
      resolve(null);
    });
    confirmBtn.addEventListener('click', () => {
      const receipt = {
        schema: 'squintly.hdr_qual.v1',
        qualified_at_utc: new Date().toISOString(),
        dynamic_range_high: caps.dynamicRangeHigh,
        color_gamut: caps.colorGamut,
        color_depth: caps.colorDepth,
        pixel_depth: caps.pixelDepth,
        device_pixel_ratio: caps.devicePixelRatio,
        viewport_scale: caps.viewportScale,
        self_report_checks: {
          os_hdr_stable_no_night_shift: checks[0].checked,
          page_zoom_100: checks[1].checked,
          separate_hdr_protocol_ack: checks[2].checked,
        },
      };
      resolve({ qualified: true, receiptJson: JSON.stringify(receipt) });
    });
  });
}
