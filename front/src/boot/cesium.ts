import { boot } from 'quasar/wrappers';
import { Ion, buildModuleUrl } from 'cesium';

export default boot(() => {
  Object.assign(window, { CESIUM_BASE_URL: '/cesium' });
  // Cesium exposes this cache reset at runtime only on some builds.
  if ('setBaseUrl' in buildModuleUrl && typeof buildModuleUrl.setBaseUrl === 'function') {
    buildModuleUrl.setBaseUrl('/cesium/');
  }

  Ion.defaultAccessToken = 'none';
});
