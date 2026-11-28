<script setup lang="ts">
import { computed, ref } from 'vue';
import { useRouter } from 'vue-router';
import { useAuthStore } from '@/stores/auth';
import { useI18n } from '@/lib/i18n';
import NavIcon from '@/components/ui/NavIcon.vue';
import ContactFormDialog from '@/components/contacts/ContactFormDialog.vue';
import type { UserRole } from '@/lib/types';

const router = useRouter();
const auth = useAuthStore();
const { pick } = useI18n();
const showContactForm = ref(false);
const initialContactRole = computed(() => (auth.can('customers.write') ? 'client' : 'supplier'));

const links: Array<{ path: string; en: string; ur: string; roles?: UserRole[] }> = [
  {
    path: '/payments',
    en: 'Receipts',
    ur: 'وصولیاں',
    roles: ['admin', 'manager', 'accountant'],
  },
  {
    path: '/expenses',
    en: 'Expenses',
    ur: 'اخراجات',
    roles: ['admin', 'manager', 'accountant'],
  },
  {
    path: '/preorders',
    en: 'Sale Orders',
    ur: 'فروخت آرڈر',
    roles: ['admin', 'manager', 'cashier'],
  },
  {
    path: 'add-contact',
    en: 'Add Customer / Supplier',
    ur: 'گاہک / سپلائر شامل کریں',
  },
  {
    path: '/sales-history',
    en: 'Sales History',
    ur: 'فروخت کی تاریخ',
    roles: ['admin', 'manager', 'accountant'],
  },
  {
    path: '/item-search',
    en: 'Adv. Item Search',
    ur: 'تفصیلی مصنوعات تلاش',
    roles: ['admin', 'manager', 'cashier', 'accountant'],
  },
  {
    path: '/estimates',
    en: 'Estimates',
    ur: 'تخمینے',
    roles: ['admin', 'manager', 'cashier'],
  },
  {
    path: '/backups',
    en: 'Backup',
    ur: 'بیک اپ',
    roles: ['admin', 'manager'],
  },
];

const visibleLinks = computed(() =>
  links.filter((link) =>
    link.path === 'add-contact'
      ? auth.can('customers.write') || auth.can('suppliers.write')
      : !!link.roles && auth.hasRole(link.roles) && auth.canRoute(link.path),
  ),
);
</script>

<template>
  <footer
    v-if="visibleLinks.length"
    class="dashboard-footer"
    :style="{ '--shortcut-count': visibleLinks.length }"
    :aria-label="pick('Quick actions', 'فوری اختیارات')"
  >
    <button
      v-for="link in visibleLinks"
      :key="link.path"
      type="button"
      class="footer-btn"
      :data-path="link.path"
      @click="link.path === 'add-contact' ? (showContactForm = true) : router.push(link.path)"
    >
      <span class="footer-icon" aria-hidden="true"
        ><NavIcon :name="link.path === 'add-contact' ? 'customers' : link.path"
      /></span>
      <span class="footer-label">{{ pick(link.en, link.ur) }}</span>
    </button>
  </footer>
  <ContactFormDialog
    v-if="showContactForm"
    v-model:open="showContactForm"
    :initial-role="initialContactRole"
  />
</template>

<style scoped>
.dashboard-footer {
  display: flex;
  align-items: center;
  justify-content: flex-start;
  flex-wrap: wrap;
  gap: 0.25rem;
  padding: 0.4rem 1rem;
  background: var(--color-surface);
  border-top: 1px solid var(--color-border);
  box-shadow: 0 -2px 6px rgba(0, 0, 0, 0.06);
}
.footer-btn {
  display: flex;
  align-items: center;
  gap: 0.4rem;
  padding: 0.3rem 0.9rem;
  border: 1px solid var(--color-border);
  border-radius: var(--radius);
  background: var(--color-background);
  color: var(--color-text-secondary);
  font-size: 0.8rem;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition:
    background 0.15s,
    color 0.15s,
    border-color 0.15s;
}
.footer-btn:hover {
  background: var(--color-hover);
  color: var(--color-text-primary);
  border-color: var(--color-primary);
}
.footer-btn:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}
.footer-icon {
  font-size: 1rem;
  line-height: 1;
}
.footer-label {
  line-height: 1.2;
}
</style>
