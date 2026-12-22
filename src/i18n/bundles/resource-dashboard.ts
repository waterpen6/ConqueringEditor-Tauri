import {
  LOCALE_MESSAGE_BUNDLE_API_VERSION,
  type LocaleMessageBundleContribution
} from "../contracts";

const zhCN = {
  "resource-dashboard.title": "开局态势",
  "resource-dashboard.embedded-label": "当前剧本态势数据"
} as const;

const enUS: Record<keyof typeof zhCN, string> = {
  "resource-dashboard.title": "Opening Balance",
  "resource-dashboard.embedded-label": "Current scenario balance data"
};

export const resourceDashboardLocaleMessages: readonly LocaleMessageBundleContribution[] = [
  {
    apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
    id: "resource-dashboard-ui",
    locale: "zh-CN",
    namespace: "resource-dashboard",
    messages: zhCN
  },
  {
    apiVersion: LOCALE_MESSAGE_BUNDLE_API_VERSION,
    id: "resource-dashboard-ui",
    locale: "en-US",
    namespace: "resource-dashboard",
    messages: enUS
  }
];
