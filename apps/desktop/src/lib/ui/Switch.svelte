<script lang="ts">
  import { isActivationKey } from "../controls";

  let {
    checked,
    disabled = false,
    labelId,
    ariaLabel,
    onchange,
  }: {
    checked: boolean;
    disabled?: boolean;
    labelId?: string;
    ariaLabel?: string;
    onchange: (value: boolean) => void;
  } = $props();
</script>

<button
  type="button"
  class="switch"
  role="switch"
  aria-checked={checked}
  aria-labelledby={labelId}
  aria-label={ariaLabel}
  {disabled}
  onclick={() => {
    if (!disabled) {
      onchange(!checked);
    }
  }}
  onkeydown={(event) => {
    if (isActivationKey(event.key)) {
      event.preventDefault();
      if (!disabled) {
        onchange(!checked);
      }
    }
  }}
>
  <span class="track" class:on={checked}>
    <span class="thumb"></span>
  </span>
</button>

<style>
  .switch {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 44px;
    height: 28px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-pill);
    background: transparent;
  }

  .track {
    position: relative;
    display: block;
    width: 40px;
    height: 20px;
    border: 1px solid var(--stroke-strong);
    border-radius: var(--radius-pill);
    background: var(--surface-control);
    transition:
      background var(--motion-control) var(--ease-standard),
      border-color var(--motion-control) var(--ease-standard);
  }

  .track.on {
    border-color: var(--accent);
    background: var(--accent);
  }

  .thumb {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 12px;
    height: 12px;
    border-radius: var(--radius-pill);
    background: var(--text-secondary);
    transition:
      transform var(--motion-control) var(--ease-standard),
      background var(--motion-control) var(--ease-standard),
      width var(--motion-control) var(--ease-standard);
  }

  .track.on .thumb {
    width: 14px;
    transform: translateX(20px);
    background: var(--on-accent);
  }

  .switch:active:not(:disabled) .thumb {
    width: 16px;
  }

  .switch:disabled {
    opacity: 0.5;
  }

  @media (prefers-reduced-motion: reduce) {
    .track,
    .thumb {
      transition-duration: 0.01ms;
    }
  }

  @media (forced-colors: active) {
    .track {
      border-color: ButtonText;
      background: ButtonFace;
    }

    .track.on {
      background: Highlight;
      border-color: Highlight;
    }

    .thumb {
      background: ButtonText;
    }

    .track.on .thumb {
      background: HighlightText;
    }
  }
</style>
