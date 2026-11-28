<script setup lang="ts">
import { computed, onMounted, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useI18n } from '@/lib/i18n';
import { useAuthStore } from '@/stores/auth';
import { useSettingsStore } from '@/stores/settings';
import { useDashboardData } from '@/composables/useDashboardData';
import DashboardTasks from '@/components/DashboardTasks.vue';
import DashboardMetrics from '@/components/dashboard/DashboardMetrics.vue';
import InventoryAlerts from '@/components/dashboard/InventoryAlerts.vue';
import NavIcon from '@/components/ui/NavIcon.vue';

const router = useRouter();
const route = useRoute();
const auth = useAuthStore();
const settingsStore = useSettingsStore();
const { pick } = useI18n();
const canViewSalesHistory = computed(() => auth.hasRole(['admin', 'manager', 'accountant']));
const canManageProducts = computed(() => auth.hasRole(['admin', 'manager']));
const {
  todaysSales,
  yesterdaySales,
  activeCustomers,
  billsToday,
  totalProducts,
  lowStockCount,
  nearExpiryCount,
  lowStockItems,
  nearExpiryItems,
  loading,
  refreshing,
  loadError,
  supportCode,
  loadDashboardData,
} = useDashboardData();
function showAlerts() {
  document.querySelector('.alerts-grid')?.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
}

onMounted(async () => {
  await settingsStore.loadSettings();
  await loadDashboardData();
});

// Refresh totals after returning from a task while preserving the dashboard layout.
watch(
  () => route.path,
  (path, previousPath) => {
    if (path === '/' && previousPath !== '/') void loadDashboardData({ background: true });
  },
);
function navigateTo(path: string) {
  router.push(path);
}
</script>

<template>
  <div class="home-view" :class="{ 'has-load-error': loadError }">
    <!-- Dashboard actions -->
    <div class="welcome-header">
      <DashboardTasks />
      <div class="dashboard-toolbar">
        <button
          type="button"
          class="dashboard-action refresh-action"
          :disabled="loading || refreshing"
          :aria-busy="refreshing"
          @click="loadDashboardData({ background: false })"
        >
          <NavIcon name="refresh" /> {{ pick('Refresh', 'تازہ کریں') }}
        </button>
      </div>
    </div>

    <div
      v-if="loadError"
      class="rounded-lg border border-banner-danger-border bg-banner-danger-bg border-banner-danger-border p-4 text-danger-text"
      role="alert"
    >
      {{
        pick(
          'Some dashboard data could not be loaded. Try Refresh.',
          'ڈیش بورڈ کا ڈیٹا لوڈ نہیں ہو سکا۔ تازہ کریں۔',
        )
      }}
      <span v-if="supportCode">
        {{ pick('Support code', 'سپورٹ کوڈ') }}: <bdi>{{ supportCode }}</bdi></span
      >
    </div>

    <!-- Stats Grid -->
    <DashboardMetrics
      :loading="loading"
      :todays-sales="todaysSales"
      :yesterday-sales="yesterdaySales"
      :active-customers="activeCustomers"
      :bills-today="billsToday"
      :total-products="totalProducts"
      :low-stock-count="lowStockCount"
      :near-expiry-count="nearExpiryCount"
      :can-view-sales-history="canViewSalesHistory"
      :can-manage-products="canManageProducts"
      :can-manage-customers="auth.hasRole(['admin', 'manager', 'cashier'])"
      @sales-history="navigateTo('/sales-history')"
      @customers="navigateTo('/customers')"
      @products="navigateTo('/products')"
      @alerts="showAlerts"
    />

    <!-- Inventory alerts -->
    <InventoryAlerts
      :loading="loading"
      :low-stock-count="lowStockCount"
      :near-expiry-count="nearExpiryCount"
      :low-stock-items="lowStockItems"
      :near-expiry-items="nearExpiryItems"
      :can-manage-products="canManageProducts"
      @products="navigateTo('/products')"
      @expiry="(batch) => router.push({ path: '/expiry-actions', query: { batch } })"
    />
  </div>
</template>

<style scoped>
/* Match the Sales terminal's 11–12px text, short controls and tight spacing. */
.home-view {
  --compact-panel: var(--color-primary-50);
  --compact-field: var(--surface-card);
  --compact-rule: var(--color-primary-400);
  --compact-ink: var(--color-primary-800);
  flex: 1;
  width: 100%;
  min-height: 0;
  max-width: none;
  margin: 0;
  padding: 10px 14px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  font:
    12px/1.25 Arial,
    Tahoma,
    sans-serif;
  font-variant-numeric: tabular-nums;
}
:global([data-theme='dark'] .home-view) {
  --compact-panel: var(--color-primary-50);
  --compact-field: var(--surface-card);
  --compact-rule: var(--color-primary-600);
  --compact-ink: var(--text-primary);
}
.home-view :deep(*) {
  box-sizing: border-box;
}
.welcome-header,
.quick-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}
.welcome-header {
  display: flex;
  gap: 8px;
}
.dashboard-toolbar {
  display: flex;
  flex: 0 0 auto;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
}
.dashboard-toolbar .refresh-action {
  display: inline-flex;
  flex: 0 0 auto;
  flex-flow: row nowrap;
  align-items: center;
  justify-content: center;
  height: 32px;
  min-height: 32px;
  min-width: 88px;
  padding: 4px 10px;
  white-space: nowrap;
}
.home-view.home-view :deep(button:not(.stat-card):not(.bill-row):not(.alert-tab):not(.task-card)) {
  height: 28px;
  min-height: 0;
  width: auto;
  padding: 3px 8px;
  border: 1px solid var(--compact-rule);
  border-radius: var(--radius-sm);
  background: var(--compact-field);
  color: var(--compact-ink);
  font:
    11px/1.2 Arial,
    Tahoma,
    sans-serif;
  box-shadow: none;
  gap: 5px;
  cursor: pointer;
}
.home-view.home-view :deep(button.bg-brand-600:not(.stat-card):not(.bill-row):not(.alert-tab)) {
  background: var(--brand-700);
  border-color: var(--brand-600);
  color: white;
}
.home-view :deep(button:disabled) {
  opacity: 0.5;
  cursor: default;
}
.home-view :deep(button:focus-visible) {
  outline: 2px solid var(--brand-600);
  outline-offset: 1px;
}
.home-view.home-view :deep(.dashboard-tasks) {
  flex: 1;
  display: grid;
  grid-template-columns: repeat(var(--task-count), minmax(0, 1fr));
  min-width: 0;
  gap: 8px;
}
.home-view.home-view :deep(.task-card) {
  width: 100%;
  min-width: 0;
  height: 64px;
  flex-direction: column;
  justify-content: center;
  padding: 5px;
  font-size: 11px;
  text-align: center;
  white-space: normal;
  border: 1px solid var(--border);
  border-bottom: 2px solid var(--brand-600);
  border-radius: var(--radius-md);
  background: var(--surface-card);
  box-shadow: var(--shadow-xs);
  transition:
    background-color var(--transition-fast),
    border-color var(--transition-fast),
    box-shadow var(--transition-fast);
}
.home-view.home-view :deep(.task-icon) {
  width: 36px;
  height: 28px;
  font-size: 24px;
  border-radius: var(--radius-sm);
  background: var(--color-primary-50);
  color: var(--color-primary-800);
}
.home-view.home-view :deep(.task-card:hover) {
  border-color: var(--color-primary-400);
  background: var(--color-primary-50);
  box-shadow: var(--shadow-sm);
}
.home-view.home-view :deep(.task-card:focus-visible) {
  outline: 2px solid var(--color-primary-600);
  outline-offset: 2px;
}
.home-view :deep(.dashboard-action .nav-icon) {
  width: 14px;
  height: 14px;
}
.quick-actions {
  flex-wrap: wrap;
}
.quick-actions :deep(button > span),
.dashboard-action > span {
  font-size: 14px;
  line-height: 1;
}
.home-view.home-view :deep(.stats-grid) {
  grid-template-columns: repeat(7, minmax(0, 1fr));
  gap: 6px;
}
.home-view.home-view :deep(.stat-card) {
  min-width: 0;
  min-height: 78px;
  padding: 8px 9px;
  gap: 4px;
  border-radius: var(--radius-md);
  box-shadow: none;
}
.home-view.home-view :deep(.stat-card.clickable:hover) {
  transform: none;
  background: var(--color-hover);
}
.home-view.home-view :deep(.stat-card-header) {
  gap: 4px;
  align-items: start;
}
.home-view.home-view :deep(.title-en),
.home-view.home-view :deep(.title-ur) {
  font:
    11px/1.25 Arial,
    Tahoma,
    sans-serif;
}
.home-view.home-view :deep(.stat-card-icon) {
  font-size: 16px;
}
.home-view.home-view :deep(.stat-card-value) {
  font:
    bold 18px/1.15 Arial,
    Tahoma,
    sans-serif;
  overflow-wrap: anywhere;
}
.home-view.home-view :deep(.stat-card-trend) {
  font-size: 10px;
  line-height: 1.2;
}
.home-view.home-view :deep(.alerts-grid) {
  height: 100%;
}
.home-view.home-view :deep(.alerts-card) {
  min-width: 0;
}
.home-view.home-view :deep(.insight-card) {
  display: flex;
  flex-direction: column;
  padding: 10px 12px;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  border-radius: var(--radius-md);
  box-shadow: none;
}
.home-view.home-view :deep(.insight-heading) {
  gap: 8px;
  margin-bottom: 4px;
  flex-shrink: 0;
}
.home-view.home-view :deep(.heading-3) {
  font:
    bold 13px/1.3 Arial,
    Tahoma,
    sans-serif;
  margin: 0 0 3px;
}
.home-view.home-view :deep(.heading-4) {
  font-size: 12px;
}
.home-view.home-view :deep(.body),
.home-view.home-view :deep(.body-sm),
.home-view.home-view :deep(.number-display-sm) {
  font:
    11px/1.25 Arial,
    Tahoma,
    sans-serif;
}
.home-view.home-view :deep(.number-display) {
  font:
    bold 18px/1.2 Arial,
    Tahoma,
    sans-serif;
}
.home-view.home-view :deep(.sales-chart) {
  flex: 1;
  min-height: 0;
  width: 100%;
  height: 100%;
}
.home-view.home-view :deep(.insight-empty),
.home-view.home-view :deep(.empty-state) {
  padding: 8px;
  font-size: 11px;
}
.home-view.home-view :deep(.empty-icon) {
  font-size: 20px;
  margin-bottom: 4px;
}
.home-view.home-view :deep(.bill-row) {
  height: 36px;
  padding: 3px 4px;
  gap: 6px;
  font-size: 11px;
}
.home-view.home-view :deep(.bill-row strong),
.home-view.home-view :deep(.bill-row b) {
  font-size: 12px;
}
.home-view.home-view :deep(.bill-row small) {
  font-size: 10px;
}
.home-view.home-view :deep(.alerts-card) {
  min-height: 0;
  padding: 0;
  border-radius: var(--radius-md);
  box-shadow: none;
}
.home-view.home-view :deep(.alerts-header) {
  flex-shrink: 0;
  padding: 7px 10px;
  gap: 8px;
  background: var(--compact-panel);
  color: var(--compact-ink);
}
.home-view.home-view :deep(.alerts-content) {
  display: flex;
  flex-direction: column;
  min-height: 0;
  padding: 0;
  overflow: hidden;
}
.home-view.home-view :deep(.alerts-table) {
  width: 100%;
  table-layout: fixed;
  border-collapse: collapse;
}
.home-view.home-view :deep(.alerts-table th) {
  height: 34px;
  padding: 3px 6px;
  position: static;
  background: var(--compact-field);
  font:
    11px/1.2 Arial,
    Tahoma,
    sans-serif;
  border-bottom: 1px solid var(--compact-rule);
}
.home-view.home-view :deep(.alerts-table th:first-child) {
  width: 28%;
}
.home-view.home-view :deep(.alerts-table td) {
  height: 36px;
  min-width: 0;
  padding: 3px 4px;
  font-size: 10px;
  line-height: 1.2;
  overflow-wrap: anywhere;
}
.home-view.home-view :deep(.alerts-table td > *) {
  max-width: 100%;
}
.home-view.home-view :deep(.alerts-table td .ui-badge) {
  white-space: normal;
  padding: 1px 3px;
  gap: 3px;
  font-size: 9px;
  line-height: 1.15;
  text-align: start;
  overflow-wrap: anywhere;
}
.home-view.home-view :deep(.alerts-table td:first-child) {
  max-height: 34px;
}
.home-view.home-view :deep(.alerts-table td button) {
  height: 24px !important;
  max-width: 100%;
  padding: 2px 4px !important;
  font-size: 9px !important;
  line-height: 1.1;
  white-space: normal;
}
.home-view.home-view :deep(.compact-pager) {
  height: 26px;
  padding: 2px 6px;
  gap: 8px;
  color: var(--compact-ink);
}
.home-view.home-view :deep(.compact-pager button) {
  height: 22px;
}
.home-view.home-view :deep(.skeleton) {
  height: 26px;
  border-radius: var(--radius-sm);
}
.home-view > [role='alert'] {
  padding: 5px 8px;
  font-size: 11px;
}
@media (min-width: 900px) and (min-height: 500px) {
  .home-view {
    height: 100%;
    display: grid;
    grid-template-rows: auto auto minmax(0, 1fr);
    overflow: hidden;
  }
  .home-view.has-load-error {
    grid-template-rows: auto auto auto minmax(0, 1fr);
  }
}
@media (max-width: 899px) {
  .home-view.home-view :deep(.stats-grid) {
    grid-template-columns: repeat(4, minmax(0, 1fr));
  }
  .home-view.home-view :deep(.alerts-card) {
    min-height: 220px;
  }
}
@media (max-width: 600px) {
  .home-view {
    padding: 8px;
  }
  .home-view.home-view :deep(.stats-grid) {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .home-view.home-view :deep(.alerts-header) {
    align-items: start;
  }
}
</style>
