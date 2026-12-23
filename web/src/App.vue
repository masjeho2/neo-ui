<template>
  <div class="aurora" aria-hidden="true">
    <span class="orb orb-a"></span>
    <span class="orb orb-b"></span>
    <span class="orb orb-c"></span>
  </div>
  <router-view v-slot="{ Component }">
    <transition name="page" mode="out-in">
      <component :is="Component" />
    </transition>
  </router-view>
</template>

<script setup>
</script>

<style>
:root {
  --bg-dark: #080b11;
  --bg-card: #111722;
  --bg-elevated: #18202c;
  --text-primary: #ffffff;
  --text-secondary: #9aa6b2;
  --text-hint: #5b6673;
  --primary: #6c63ff;
  --primary-dark: #5a52d5;
  --accent: #00d9ff;
  --success: #00e676;
  --danger: #ff5252;
  --warning: #ffd740;
  --glass-stroke: rgba(255, 255, 255, 0.10);
  --glass-fill: rgba(19, 26, 37, 0.68);
  --shadow-card: 0 10px 34px rgba(0, 0, 0, 0.28), inset 0 1px 0 rgba(255, 255, 255, 0.05);
  --radius: 16px;
}

* {
  box-sizing: border-box;
}

html,
body {
  margin: 0;
  padding: 0;
  min-height: 100%;
  background: var(--bg-dark);
  color: var(--text-primary);
  font-family: 'Inter', 'Segoe UI', 'Helvetica Neue', Helvetica, Arial, sans-serif;
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
  -webkit-tap-highlight-color: transparent;
  overflow-x: hidden;
}

#app {
  min-height: 100vh;
  position: relative;
  isolation: isolate;
  background:
    radial-gradient(900px 500px at 15% -10%, rgba(108, 99, 255, 0.16), transparent 60%),
    radial-gradient(700px 450px at 95% 0%, rgba(0, 217, 255, 0.09), transparent 55%),
    var(--bg-dark);
}

/* ---------- animasi latar belakang ---------- */
.aurora {
  position: fixed;
  inset: 0;
  z-index: -1;
  overflow: hidden;
  pointer-events: none;
}

.orb {
  position: absolute;
  border-radius: 50%;
  filter: blur(90px);
  opacity: 0.55;
  will-change: transform;
}

.orb-a {
  width: 420px;
  height: 420px;
  top: -140px;
  left: -90px;
  background: radial-gradient(circle, rgba(108, 99, 255, 0.34), transparent 65%);
  animation: drift-a 18s ease-in-out infinite alternate;
}

.orb-b {
  width: 380px;
  height: 380px;
  top: 20%;
  right: -140px;
  background: radial-gradient(circle, rgba(0, 217, 255, 0.22), transparent 65%);
  animation: drift-b 22s ease-in-out infinite alternate;
}

.orb-c {
  width: 340px;
  height: 340px;
  bottom: -140px;
  left: 35%;
  background: radial-gradient(circle, rgba(0, 230, 118, 0.13), transparent 65%);
  animation: drift-c 26s ease-in-out infinite alternate;
}

@keyframes drift-a {
  from { transform: translate3d(0, 0, 0) scale(1); }
  to { transform: translate3d(60px, 40px, 0) scale(1.12); }
}

@keyframes drift-b {
  from { transform: translate3d(0, 0, 0) scale(1); }
  to { transform: translate3d(-70px, 50px, 0) scale(1.1); }
}

@keyframes drift-c {
  from { transform: translate3d(0, 0, 0) scale(1); }
  to { transform: translate3d(40px, -50px, 0) scale(1.15); }
}

/* ---------- transisi halaman ---------- */
.page-enter-active,
.page-leave-active {
  transition: opacity 0.18s ease, transform 0.18s ease;
}

.page-enter-from {
  opacity: 0;
  transform: translateY(6px);
}

.page-leave-to {
  opacity: 0;
  transform: translateY(-4px);
}

/* ---------- scrollbar ---------- */
::-webkit-scrollbar {
  width: 9px;
  height: 9px;
}

::-webkit-scrollbar-track {
  background: transparent;
}

::-webkit-scrollbar-thumb {
  background: rgba(255, 255, 255, 0.12);
  border-radius: 999px;
  border: 2px solid transparent;
  background-clip: content-box;
}

::-webkit-scrollbar-thumb:hover {
  background: rgba(255, 255, 255, 0.22);
  border: 2px solid transparent;
  background-clip: content-box;
}

/* ---------- Element Plus dark overrides ---------- */
.el-card {
  --el-card-bg-color: var(--bg-card);
  --el-card-border-color: var(--glass-stroke);
  background: var(--glass-fill);
  backdrop-filter: blur(14px);
  -webkit-backdrop-filter: blur(14px);
  border: 1px solid var(--glass-stroke);
  border-radius: 18px;
  color: var(--text-primary);
}

.el-card__header {
  border-bottom: 1px solid rgba(255, 255, 255, 0.06);
  color: var(--text-primary);
  font-weight: 600;
}

.el-form-item__label {
  color: var(--text-secondary) !important;
}

.el-input__wrapper,
.el-textarea__inner,
.el-select__wrapper {
  background: rgba(255, 255, 255, 0.04) !important;
  box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.10) inset !important;
  border-radius: 10px;
  color: var(--text-primary);
  transition: box-shadow 0.18s ease, background 0.18s ease;
}

.el-input__inner,
.el-textarea__inner {
  color: var(--text-primary) !important;
}

.el-input__inner::placeholder {
  color: var(--text-hint) !important;
}

.el-input__wrapper.is-focus,
.el-select__wrapper.is-focused {
  box-shadow: 0 0 0 1px var(--accent) inset, 0 0 0 3px rgba(0, 217, 255, 0.12) !important;
}

.el-select__placeholder {
  color: var(--text-hint) !important;
}

.el-select-dropdown,
.el-popper.is-light,
.el-picker-panel {
  background: var(--bg-elevated) !important;
  border-color: var(--glass-stroke) !important;
  border-radius: 12px !important;
}

.el-select-dropdown__item,
.el-popper.is-light .el-popper__arrow::before {
  color: var(--text-secondary);
  background: var(--bg-elevated) !important;
}

.el-select-dropdown__item.is-hovering,
.el-select-dropdown__item:hover {
  background: rgba(0, 217, 255, 0.10) !important;
  color: var(--text-primary);
}

.el-select-dropdown__item.is-selected {
  color: var(--accent) !important;
}

.el-button {
  --el-button-bg-color: rgba(255, 255, 255, 0.05);
  --el-button-border-color: rgba(255, 255, 255, 0.12);
  --el-button-text-color: #cfd8e3;
  --el-button-hover-bg-color: rgba(255, 255, 255, 0.09);
  --el-button-hover-border-color: rgba(255, 255, 255, 0.2);
  --el-button-hover-text-color: #fff;
  border-radius: 10px;
  transition: transform 0.14s ease, background 0.18s ease, border-color 0.18s ease, box-shadow 0.18s ease;
}

.el-button:active:not(.is-disabled) {
  transform: scale(0.97);
}

.el-button--primary {
  --el-button-bg-color: var(--primary);
  --el-button-border-color: var(--primary);
  --el-button-text-color: #fff;
  --el-button-hover-bg-color: var(--primary-dark);
  --el-button-hover-border-color: var(--primary-dark);
  --el-button-hover-text-color: #fff;
  --el-button-disabled-bg-color: rgba(108, 99, 255, 0.35);
  --el-button-disabled-border-color: transparent;
  --el-button-disabled-text-color: rgba(255, 255, 255, 0.55);
  box-shadow: 0 6px 18px rgba(108, 99, 255, 0.28);
}

.el-button--primary:hover:not(.is-disabled) {
  box-shadow: 0 8px 24px rgba(108, 99, 255, 0.4);
}

.el-button--success {
  --el-button-bg-color: #00c853;
  --el-button-border-color: #00c853;
  --el-button-text-color: #05231a;
}

.el-button--danger {
  --el-button-bg-color: #e53935;
  --el-button-border-color: #e53935;
  --el-button-text-color: #fff;
}

.el-alert {
  border-radius: 14px;
  border: 1px solid var(--glass-stroke);
}

.el-alert--success.is-light {
  background: rgba(0, 230, 118, 0.10) !important;
  color: var(--success) !important;
}

.el-alert--info.is-light {
  background: rgba(0, 217, 255, 0.08) !important;
  color: var(--text-secondary) !important;
}

.el-alert__description,
.el-alert__title {
  color: inherit !important;
}

.el-descriptions {
  --el-descriptions-table-border: 1px solid rgba(255, 255, 255, 0.08);
}

.el-descriptions__label.el-descriptions__cell.is-bordered-label {
  background: rgba(255, 255, 255, 0.03) !important;
  color: var(--text-secondary) !important;
}

.el-descriptions__content.el-descriptions__cell.is-bordered-content {
  background: transparent !important;
  color: var(--text-primary) !important;
}

.el-descriptions__body {
  background: transparent !important;
}

.el-table {
  --el-table-bg-color: transparent;
  --el-table-tr-bg-color: transparent;
  --el-table-header-bg-color: rgba(255, 255, 255, 0.03);
  --el-table-border-color: rgba(255, 255, 255, 0.07);
  --el-table-text-color: var(--text-secondary);
  --el-table-header-text-color: var(--text-secondary);
  background: transparent;
}

.el-table th.el-table__cell {
  background: rgba(255, 255, 255, 0.03) !important;
}

.el-table tr,
.el-table td.el-table__cell {
  background: transparent !important;
}

.el-switch__label {
  color: var(--text-secondary);
}

.el-divider {
  border-color: rgba(255, 255, 255, 0.08);
}

.el-empty__description p {
  color: var(--text-secondary);
}

.el-overlay {
  background: rgba(4, 7, 11, 0.72);
  backdrop-filter: blur(4px);
}

.el-dialog {
  background: var(--bg-card);
  border: 1px solid var(--glass-stroke);
  border-radius: 18px;
  max-width: calc(100vw - 20px);
  box-shadow: 0 30px 80px rgba(0, 0, 0, 0.55);
}

.el-dialog__title {
  color: var(--text-primary);
}

.el-dialog__body {
  color: var(--text-secondary);
}

.el-message-box {
  background: var(--bg-elevated);
  border: 1px solid var(--glass-stroke);
  border-radius: 16px;
  max-width: calc(100vw - 24px);
}

.el-message-box__title,
.el-message-box__content {
  color: var(--text-primary);
}

.el-input-number {
  max-width: 100%;
}

/* ---------- form & elemen mobile ---------- */
@media (max-width: 640px) {
  .el-form-item {
    flex-direction: column;
    align-items: stretch;
    margin-bottom: 14px;
  }

  .el-form-item__label {
    width: auto !important;
    justify-content: flex-start !important;
    text-align: left !important;
    margin-bottom: 4px;
    line-height: 1.4 !important;
    height: auto !important;
    font-size: 12px;
  }

  .el-form-item__content {
    margin-left: 0 !important;
    width: 100%;
    min-width: 0;
  }

  .el-form-item__content > * {
    max-width: 100%;
  }

  .el-dialog {
    margin-top: 4vh !important;
    width: calc(100vw - 20px) !important;
    border-radius: 16px;
  }

  .el-dialog__body {
    padding: 12px 14px !important;
    max-height: 70vh;
    overflow-y: auto;
  }

  .el-dialog__header {
    padding: 14px 14px 6px !important;
  }

  .el-dialog__footer {
    padding: 8px 14px 14px !important;
  }

  .el-message {
    width: calc(100vw - 24px) !important;
    min-width: 0 !important;
  }
}

@media (prefers-reduced-motion: reduce) {
  .orb,
  .page-enter-active,
  .page-leave-active {
    animation: none !important;
    transition: none !important;
  }
}
</style>
