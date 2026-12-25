// TerminusM True-Peak Lookahead Limiter (AudioWorklet Processor)
// 4x Catmull-Rom oversampled inter-sample peak detector + 3ms stereo-linked lookahead delay.
// Targets -1.2 dBTP by default to prevent DAC inter-sample clipping and avoid Windows CAudioLimiter.

class TerminusTruePeakLimiterProcessor extends AudioWorkletProcessor {
  static get parameterDescriptors() {
    return [
      {
        name: "ceilingDb",
        defaultValue: -1.2,
        minValue: -6.0,
        maxValue: -0.3,
        automationRate: "k-rate",
      },
      {
        name: "bypass",
        defaultValue: 0,
        minValue: 0,
        maxValue: 1,
        automationRate: "k-rate",
      },
    ];
  }

  constructor() {
    super();
    this.sr = sampleRate || 48000;
    this.lookaheadSamples = Math.max(16, Math.ceil(this.sr * 0.003));
    this.delayL = new Float32Array(this.lookaheadSamples);
    this.delayR = new Float32Array(this.lookaheadSamples);
    this.writeIdx = 0;

    // 4-sample interpolation history per channel for Catmull-Rom 4x oversampling
    this.histL = new Float32Array(4);
    this.histR = new Float32Array(4);

    // Gain smoothing (fast attack tied to lookahead, transparent 180ms release to prevent vocal ducking)
    this.gain = 1.0;
    this.wasBypassed = false;
    this.attackCoeff = 1.0 - Math.exp(-1.0 / Math.max(1, this.lookaheadSamples * 0.45));
    this.releaseCoeff = 1.0 - Math.exp(-1.0 / Math.max(1, this.sr * 0.180));

    // Telemetry accumulator posted ~15 Hz
    this.meterPeak = 0;
    this.meterMinGain = 1.0;
    this.samplesSinceReport = 0;
    this.reportInterval = Math.max(512, Math.floor(this.sr / 15));
  }

  // Evaluate 4x Catmull-Rom cubic interpolation peaks between p1 and p2
  estimateTruePeak(h, x) {
    const p0 = h[0];
    const p1 = h[1];
    const p2 = h[2];
    const p3 = h[3];
    h[0] = p1;
    h[1] = p2;
    h[2] = p3;
    h[3] = x;

    let maxAbs = Math.abs(p1);
    const a2 = Math.abs(p2);
    if (a2 > maxAbs) maxAbs = a2;

    // 3 interior oversampled points at t = 0.25, 0.50, 0.75
    const ts = [0.25, 0.5, 0.75];
    for (let k = 0; k < 3; k++) {
      const t = ts[k];
      const t2 = t * t;
      const t3 = t2 * t;
      const y =
        0.5 *
        (2 * p1 +
          (-p0 + p2) * t +
          (2 * p0 - 5 * p1 + 4 * p2 - p3) * t2 +
          (-p0 + 3 * p1 - 3 * p2 + p3) * t3);
      const ay = Math.abs(y);
      if (ay > maxAbs) maxAbs = ay;
    }
    return Number.isFinite(maxAbs) ? maxAbs : 0;
  }

  process(inputs, outputs, parameters) {
    const input = inputs[0];
    const output = outputs[0];
    if (!input || !output || output.length === 0) {
      return true;
    }

    const inL = input[0];
    const inR = input[1] || inL;
    const outL = output[0];
    const outR = output[1] || outL;
    if (!inL || !outL) {
      return true;
    }

    const bypass = (parameters.bypass[0] || 0) >= 0.5;
    if (bypass && !this.wasBypassed) {
      this.delayL.fill(0);
      this.delayR.fill(0);
      this.histL.fill(0);
      this.histR.fill(0);
      this.writeIdx = 0;
      this.gain = 1.0;
    }
    this.wasBypassed = bypass;

    const ceilingDb = parameters.ceilingDb[0] ?? -1.2;
    const ceilingLin = Math.pow(10, ceilingDb / 20);
    const len = outL.length;

    if (!Number.isFinite(this.gain) || this.gain <= 0) {
      this.gain = 1.0;
    }

    for (let i = 0; i < len; i++) {
      const rawL = inL[i];
      const rawR = inR[i];
      const xL = Number.isFinite(rawL) && Math.abs(rawL) >= 1e-20 ? rawL : 0;
      const xR = Number.isFinite(rawR) && Math.abs(rawR) >= 1e-20 ? rawR : 0;

      if (bypass) {
        outL[i] = xL;
        if (outR !== outL) outR[i] = xR;
        const rawPeak = Math.max(Math.abs(xL), Math.abs(xR));
        if (rawPeak > this.meterPeak) this.meterPeak = rawPeak;
        continue;
      }

      const delayedL = this.delayL[this.writeIdx];
      const delayedR = this.delayR[this.writeIdx];
      this.delayL[this.writeIdx] = xL;
      this.delayR[this.writeIdx] = xR;
      this.writeIdx = (this.writeIdx + 1) % this.lookaheadSamples;

      const tpL = this.estimateTruePeak(this.histL, xL);
      const tpR = this.estimateTruePeak(this.histR, xR);
      const linkPeak = Math.max(tpL, tpR, Math.abs(delayedL), Math.abs(delayedR));

      const targetGain = linkPeak > ceilingLin ? ceilingLin / Math.max(linkPeak, 1e-6) : 1.0;
      if (targetGain < this.gain) {
        this.gain += (targetGain - this.gain) * this.attackCoeff;
      } else {
        this.gain += (targetGain - this.gain) * this.releaseCoeff;
      }

      // Hard safety clamp at ceiling in case an ultra-fast step slips past lookahead ramp
      let yL = delayedL * this.gain;
      let yR = delayedR * this.gain;
      const outAbs = Math.max(Math.abs(yL), Math.abs(yR));
      if (outAbs > ceilingLin) {
        const clampScale = ceilingLin / outAbs;
        yL *= clampScale;
        yR *= clampScale;
      }

      outL[i] = yL;
      if (outR !== outL) outR[i] = yR;

      const finalPeak = Math.max(Math.abs(yL), Math.abs(yR));
      if (finalPeak > this.meterPeak) this.meterPeak = finalPeak;
      if (this.gain < this.meterMinGain) this.meterMinGain = this.gain;
    }

    this.samplesSinceReport += len;
    if (this.samplesSinceReport >= this.reportInterval) {
      const peakDb =
        this.meterPeak > 1e-5 ? Math.max(-60, 20 * Math.log10(this.meterPeak)) : -60;
      const reductionDb =
        this.meterMinGain < 0.9999 ? Math.max(-24, 20 * Math.log10(this.meterMinGain)) : 0;
      this.port.postMessage({ truePeakDb: peakDb, reductionDb });
      this.meterPeak = 0;
      this.meterMinGain = 1.0;
      this.samplesSinceReport = 0;
    }

    return true;
  }
}

registerProcessor("terminus-true-peak-limiter", TerminusTruePeakLimiterProcessor);
