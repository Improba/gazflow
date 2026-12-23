import { createRouter, createMemoryHistory, createWebHistory } from 'vue-router';
import { isDesktop } from 'src/services/desktop';

const studyPage = () => import('src/pages/StudiesV2Page.vue');
const mapPage = () => import('src/pages/StudyMapV2Page.vue');
const requestPage = () => import('src/pages/StudyRequestsV2Page.vue');

const routes = [
  {
    path: '/',
    component: () => import('src/layouts/StudiesLayout.vue'),
    children: [
      { path: '', name: 'dashboard', component: studyPage },
      { path: 'studies-v2', name: 'studies-v2', redirect: { name: 'dashboard' } },
      { path: 'map', name: 'map', component: mapPage },
      { path: 'workspace', name: 'workspace', component: mapPage },
      { path: 'import', name: 'import', component: () => import('src/pages/ImportV2Page.vue') },
      { path: 'contingency', name: 'contingency', component: requestPage, props: { mode: 'contingency' } },
      { path: 'calibration', name: 'calibration', component: requestPage, props: { mode: 'calibration' } },
      { path: 'compare', name: 'comparison', component: requestPage, props: { mode: 'comparison' } },
      { path: 'capacity', name: 'capacity', component: requestPage, props: { mode: 'capacity' } },
      { path: 'batch', name: 'batch', component: requestPage, props: { mode: 'batch' } },
      { path: 'transient', name: 'transient', component: () => import('src/pages/TransientV2Page.vue') },
      { path: 'transport-plan', name: 'transport-plan', component: () => import('src/pages/TransportPlanPage.vue') },
      { path: 'transient-v2', name: 'transient-v2', redirect: { name: 'transient' } },
      ...(isDesktop ? [{
        path: 'settings', name: 'settings', component: () => import('src/pages/DesktopSettingsPage.vue'),
      }] : []),
      { path: 'exports', name: 'exports', component: () => import('src/pages/StudyArchivesV2Page.vue') },
    ],
  },
];

export default createRouter({
  history: typeof window !== 'undefined' ? createWebHistory() : createMemoryHistory(),
  routes,
});
