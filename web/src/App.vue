<template>
  <router-view />
</template>

<script setup>
</script>

<style>
:root {
  --bg-dark: #0a0e14;
  --bg-card: #121821;
  --bg-elevated: #1a222d;
  --text-primary: #ffffff;
  --text-secondary: #9aa6b2;
  --text-hint: #56606b;
  --primary: #6c63ff;
  --primary-dark: #5a52d5;
  --accent: #00d9ff;
  --success: #00e676;
  --danger: #ff5252;
  --warning: #ffd740;
  --glass-stroke: rgba(255, 255, 255, 0.12);
  --glass-fill: rgba(21, 28, 38, 0.72);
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
}

#app {
  min-height: 100vh;
  background:
    radial-gradient(900px 500px at 15% -10%, rgba(108, 99, 255, 0.18), transparent 60%),
    radial-gradient(700px 450px at 95% 0%, rgba(0, 217, 255, 0.10), transparent 55%),
    var(--bg-dark);
}

/* ---------- Element Plus dark overrides ---------- */
.el-card {
  --el-card-bg-color: var(--bg-card);
  --el-card-border-color: var(--glass-stroke);
  background: var(--glass-fill);
  backdrop-filter: blur(14px);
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
  box-shadow: 0 0 0 1px var(--accent) inset !important;
}

.el-select__placeholder {
  color: var(--text-hint) !important;
}

.el-select-dropdown,
.el-popper.is-light,
.el-picker-panel {
  background: var(--bg-elevated) !important;
  border-color: var(--glass-stroke) !important;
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
}

.el-dialog {
  background: var(--bg-card);
  border: 1px solid var(--glass-stroke);
  border-radius: 18px;
}

.el-dialog__title {
  color: var(--text-primary);
}

.el-message-box {
  background: var(--bg-elevated);
  border: 1px solid var(--glass-stroke);
  border-radius: 16px;
}

.el-message-box__title,
.el-message-box__content {
  color: var(--text-primary);
}
</style>
