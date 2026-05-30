/** FRUBench 应用根：路由调度（简单状态路由，无需 react-router）。 */
import { useState } from "react";
import { AppLayout } from "./app/AppLayout";
import { ConnectionPage } from "./features/connection/ConnectionPage";
import { FruPage } from "./features/fru/FruPage";
import { ProfilePage } from "./features/profile/ProfilePage";
import { SettingsPage } from "./features/settings/SettingsPage";
import { AuditPage } from "./features/audit/AuditPage";
import { Placeholder } from "./features/Placeholder";

export function App() {
  const [page, setPage] = useState("conn");

  let body;
  switch (page) {
    case "conn":
      body = <ConnectionPage />;
      break;
    case "fru":
      body = <FruPage />;
      break;
    case "profile":
      body = <ProfilePage />;
      break;
    case "settings":
      body = <SettingsPage />;
      break;
    case "bin":
      body = <Placeholder title="离线 bin 编辑：导入→解析→编辑→重建（修正 checksum）→导出/整块写回" pr="PR4" />;
      break;
    case "batch":
      body = <Placeholder title="批量刷写：CSV/模板→任务队列→逐机备份/写/校验→失败重试" pr="PR5" />;
      break;
    case "backup":
      body = <Placeholder title="备份/恢复：集中查看历史备份 bin、检索、一键回写恢复（备份永不自动删）" pr="PR3" />;
      break;
    case "audit":
      body = <AuditPage />;
      break;
    default:
      body = <ConnectionPage />;
  }

  return (
    <AppLayout page={page} onNavigate={setPage}>
      {body}
    </AppLayout>
  );
}

