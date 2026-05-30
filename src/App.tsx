/** FRUBench 应用根：路由调度（简单状态路由，无需 react-router）。 */
import { useState } from "react";
import { AppLayout } from "./app/AppLayout";
import { ConnectionPage } from "./features/connection/ConnectionPage";
import { FruPage } from "./features/fru/FruPage";
import { ProfilePage } from "./features/profile/ProfilePage";
import { SettingsPage } from "./features/settings/SettingsPage";
import { AuditPage } from "./features/audit/AuditPage";
import { BinPage } from "./features/bin/BinPage";
import { BatchPage } from "./features/batch/BatchPage";
import { BackupPage } from "./features/backup/BackupPage";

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
      body = <BinPage />;
      break;
    case "batch":
      body = <BatchPage />;
      break;
    case "backup":
      body = <BackupPage />;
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

