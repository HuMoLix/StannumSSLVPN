<template>
  <div class="login-backdrop" aria-hidden="true">
    <svg
      class="login-backdrop-svg"
      viewBox="0 0 800 600"
      fill="none"
      preserveAspectRatio="xMidYMid slice"
      xmlns="http://www.w3.org/2000/svg"
    >
      <defs>
        <linearGradient id="snWaveDeep" x1="0" y1="600" x2="800" y2="380" gradientUnits="userSpaceOnUse">
          <stop offset="0%" style="stop-color: var(--sn-backdrop-primary); stop-opacity: 0.09" />
          <stop offset="55%" style="stop-color: var(--sn-backdrop-secondary); stop-opacity: 0.05" />
          <stop offset="100%" style="stop-color: var(--sn-backdrop-primary); stop-opacity: 0.02" />
        </linearGradient>
        <linearGradient id="snWaveSoft" x1="800" y1="600" x2="0" y2="420" gradientUnits="userSpaceOnUse">
          <stop offset="0%" style="stop-color: var(--sn-backdrop-secondary); stop-opacity: 0.08" />
          <stop offset="60%" style="stop-color: var(--sn-backdrop-primary); stop-opacity: 0.04" />
          <stop offset="100%" style="stop-color: var(--sn-backdrop-secondary); stop-opacity: 0" />
        </linearGradient>
        <radialGradient id="snGlowTopRight" cx="0" cy="0" r="1" gradientUnits="userSpaceOnUse" gradientTransform="translate(720 60) rotate(135) scale(340)">
          <stop offset="0%" style="stop-color: var(--sn-backdrop-secondary); stop-opacity: 0.08" />
          <stop offset="100%" style="stop-color: var(--sn-backdrop-secondary); stop-opacity: 0" />
        </radialGradient>
        <radialGradient id="snGlowLeft" cx="0" cy="0" r="1" gradientUnits="userSpaceOnUse" gradientTransform="translate(80 420) rotate(-25) scale(280)">
          <stop offset="0%" style="stop-color: var(--sn-backdrop-primary); stop-opacity: 0.06" />
          <stop offset="100%" style="stop-color: var(--sn-backdrop-primary); stop-opacity: 0" />
        </radialGradient>
        <pattern id="snGrid" width="32" height="32" patternUnits="userSpaceOnUse">
          <path
            d="M 32 0 L 0 0 0 32"
            fill="none"
            style="stroke: var(--sn-backdrop-primary); stroke-opacity: 0.035"
            stroke-width="1"
          />
        </pattern>
        <linearGradient id="snGridMaskGrad" x1="0" y1="0" x2="800" y2="600" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stop-color="#FFFFFF" stop-opacity="0.9" />
          <stop offset="35%" stop-color="#FFFFFF" stop-opacity="0.1" />
          <stop offset="65%" stop-color="#FFFFFF" stop-opacity="0.1" />
          <stop offset="100%" stop-color="#FFFFFF" stop-opacity="0.85" />
        </linearGradient>
        <mask id="snGridMask">
          <rect width="800" height="600" fill="url(#snGridMaskGrad)" />
        </mask>
      </defs>

      <!-- Subtle enterprise blueprint grid strongest at corners -->
      <rect width="800" height="600" fill="url(#snGrid)" mask="url(#snGridMask)" />

      <!-- Soft corporate blue ambient glows -->
      <rect width="800" height="600" fill="url(#snGlowTopRight)" />
      <rect width="800" height="600" fill="url(#snGlowLeft)" />

      <!-- Concentric security radar arcs (top-right flank) -->
      <g style="stroke: var(--sn-backdrop-primary); stroke-opacity: 0.07" stroke-width="1">
        <circle cx="755" cy="35" r="110" />
        <circle cx="755" cy="35" r="175" stroke-dasharray="4 6" />
        <circle cx="755" cy="35" r="245" />
      </g>

      <!-- Left flank network topology lines (kept clear of center form) -->
      <g style="stroke: var(--sn-backdrop-primary); stroke-opacity: 0.11" stroke-width="1" stroke-linecap="round">
        <line x1="48" y1="186" x2="122" y2="232" />
        <line x1="122" y1="232" x2="86" y2="318" />
        <line x1="122" y1="232" x2="178" y2="266" />
        <line x1="86" y1="318" x2="156" y2="386" />
        <line x1="48" y1="186" x2="20" y2="264" />
        <line x1="20" y1="264" x2="86" y2="318" />
      </g>
      <g style="fill: var(--sn-backdrop-primary); fill-opacity: 0.18">
        <circle cx="48" cy="186" r="3" />
        <circle cx="122" cy="232" r="3.5" />
        <circle cx="86" cy="318" r="2.5" />
        <circle cx="178" cy="266" r="2.5" />
        <circle cx="156" cy="386" r="2" />
        <circle cx="20" cy="264" r="2" />
      </g>

      <!-- Right flank network topology lines + geometric shield silhouette -->
      <g style="stroke: var(--sn-backdrop-secondary); stroke-opacity: 0.12" stroke-width="1" stroke-linecap="round">
        <line x1="744" y1="196" x2="676" y2="246" />
        <line x1="676" y1="246" x2="720" y2="334" />
        <line x1="676" y1="246" x2="628" y2="288" />
        <line x1="720" y1="334" x2="652" y2="392" />
        <line x1="744" y1="196" x2="780" y2="282" />
        <line x1="780" y1="282" x2="720" y2="334" />
      </g>
      <g style="fill: var(--sn-backdrop-secondary); fill-opacity: 0.18">
        <circle cx="744" cy="196" r="3" />
        <circle cx="676" cy="246" r="3.5" />
        <circle cx="720" cy="334" r="2.5" />
        <circle cx="628" cy="288" r="2" />
        <circle cx="652" cy="392" r="2.5" />
        <circle cx="780" cy="282" r="2" />
      </g>

      <!-- Minimal right-bottom hexagonal security shield outline -->
      <path
        d="M684 368L726 384V422C726 452 707 472 684 484C661 472 642 452 642 422V384L684 368Z"
        style="stroke: var(--sn-backdrop-primary); stroke-opacity: 0.075; fill: var(--sn-backdrop-primary); fill-opacity: 0.02"
        stroke-width="1.5"
      />
      <path
        d="M684 388L710 398V421C710 440 698 453 684 461C670 453 658 440 658 421V398L684 388Z"
        style="stroke: var(--sn-backdrop-secondary); stroke-opacity: 0.07"
        stroke-width="1"
        fill="none"
      />

      <!-- Flowing corporate SSLVPN wave ribbons along bottom -->
      <path
        d="M-20 492C140 452 290 558 470 508C610 468 710 434 820 466V620H-20V492Z"
        fill="url(#snWaveDeep)"
      />
      <path
        d="M-20 536C160 496 340 582 540 526C665 492 745 480 820 504V620H-20V536Z"
        fill="url(#snWaveSoft)"
      />
      <path
        d="M-20 492C140 452 290 558 470 508C610 468 710 434 820 466"
        style="stroke: var(--sn-backdrop-primary); stroke-opacity: 0.12"
        stroke-width="1.2"
        fill="none"
      />
      <path
        d="M-20 536C160 496 340 582 540 526C665 492 745 480 820 504"
        style="stroke: var(--sn-backdrop-secondary); stroke-opacity: 0.11"
        stroke-width="1"
        fill="none"
      />
    </svg>
  </div>
</template>
