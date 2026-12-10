<script lang="ts">
  let { size = 24 }: { size?: number } = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 64 64"
  fill="none"
  aria-hidden="true"
>
  <path
    d="M14 31a18 18 0 0 1 36 0v15l-6-4-6 4-6-4-6 4-6-4-6 4V31Z"
    fill="currentColor"
  />
  <circle cx="24" cy="30" r="3" fill="var(--logo-eye)" />
  <circle cx="40" cy="30" r="3" fill="var(--logo-eye)" />
</svg>
