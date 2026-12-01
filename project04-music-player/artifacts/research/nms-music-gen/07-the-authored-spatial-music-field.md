## 7. The authored spatial music field

### 7.1 Equation

The exported 2D positions and elliptical influence regions are operational controls over layer attenuation. For a normalized control point `(x, y)`, define:

```text
gx = GridXpos / 100
gy = GridYpos / 100
ox = Oval_Ratio_X / 100
oy = Oval_Ratio_Y / 100

r = sqrt(((gx - x) / ox)^2 + ((gy - y) / oy)^2)
inner = min(Min_Influence_Dist, Max_Influence_Dist) / 100
outer = max(Min_Influence_Dist, Max_Influence_Dist) / 100
width = max(outer - inner, 0.01)

attenuation = 1 - clamp((r - inner) / width, 0, 1)
```

Inside the inner ellipse the attenuation is 1. It falls linearly in elliptical radius across the annulus and reaches 0 at the outer ellipse. The width floor is important when endpoints coincide. It is a linear radial attenuation, not an inverse-square acoustic propagation law or an area-weighted probability.

This formula matched the extracted function with maximum errors around 1.94e-7 in Map and 1.79e-7 in the eight-minute Planet_17 path; run0013’s selected sample points compared exactly in its recorded checks. Those tolerances reflect single-precision arithmetic and the tested positions. They do not establish behavior for malformed parameters such as zero oval axes.

The coordinates are **Pulse control space**, not stereo pan positions, physical planetary coordinates or positions recovered from the game’s actual input controller. That controller’s mapping remains open. The authored shapes nevertheless provide a useful musical terrain for our own navigator.

### 7.2 Continuous versus onset-latched gain

For ContinuousVolume=true, active voices follow the field as the point moves. For false, the attenuation is sampled at onset and retained for the voice. The prototype’s basic linear gain is approximately:

```text
(scene_volume / 100) * (event_volume / 100) * attenuation
```

The real code sends volume values to Wwise runtime controls. The actual RTPC curve, interpolation, routing and effects are not fully modeled by the above multiplication. The distinction between following and latching is recovered; the final acoustic transfer function remains partly approximate.

### 7.3 The eight-minute Planet_17 experiment

Planet_17 has four parts. Its broad Keys and Texture fields leave a persistent identity while High and Soft change more strongly along the tested path:

| Part | Centre | Oval scales | Influence radii | Event volume | Beat interval | Continuous |
|---|---|---|---|---|---|---|
| High | (0.48, 0.97) | (1.00, 0.46) | 0.53–0.83 | 20–30 | 4–8 | true |
| Keys | (0.49, 0.48) | (1.00, 1.00) | 0.75–0.82 | 50–70 | 9–24 | false |
| Soft | (0.48, 0.51) | (1.00, 0.45) | 0.40–0.79 | 30 | 6–9 | false |
| Texture | (0.50, 0.47) | (1.00, 1.00) | 0.78–0.89 | 10–22 | 16–22 | false |

Seed 108 ran continuously for 480 seconds. The point stayed home at (0.48,0.50) until 60s, reached (0.28,0.72) at 180s, reached (0.82,0.95) at 320s, held to 360s, returned home by 420s, and held to 480s. Between knots it used quintic smoothstep:

```text
s(u) = 10u^3 - 15u^4 + 6u^5, for 0 <= u <= 1
```

This gives zero first and second derivatives at segment endpoints. It was our path choice, not a recovered HG path-planning rule. There were 182 events, 112 distinct selected clips, 15 skipped Soft triggers outside its field, up to seven active source voices including silent High instances, and 87 tails extending beyond the next same-part trigger. All 479 ordinary beat updates and generated arguments matched the bounded compiled-code capture, and sample/gain checks passed. Duncan explicitly called the experiment a success. [Run0009 report](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0009/report.md), [assessment](/Users/oubiwann/Documents/ChatGPT/Gaming/nms-music-lab/runs/run0009/listening-assessment.md).

### 7.4 The legacy Planet_02 balance

The accepted D exemplar and the long journey’s D visits use **attenuation forced to 1 for all five parts**, continuing the earlier preview’s full-layer balance. This is an explicit artistic anchor. It is not equivalent to placing the control point at (0.5,0.5): that position would suppress some Mallet/Juno material in this family.

A future faithful mode and a listener-preferred full-layer mode should be distinguishable in state and provenance. Retaining the approved sound is a valid product choice; labeling it as an exact consequence of a centre point would lose important knowledge.
