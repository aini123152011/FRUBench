import { useEffect, useState } from "react";
import { detectIpmitool, listProfiles } from "./api";
import type { IpmitoolInfo, Profile } from "./types";

/**
 * PR1 最小占位页面：探测 ipmitool 并列出 profile，验证前后端 IPC 通路。
 * 完整界面（连接面板、字段编辑、命令预演、批量队列）将在后续 PR 经 /frontend-design 设计后实现。
 */
export function App() {
  const [ipmitool, setIpmitool] = useState<IpmitoolInfo | null>(null);
  const [ipmitoolError, setIpmitoolError] = useState<string | null>(null);
  const [profiles, setProfiles] = useState<Profile[]>([]);

  useEffect(() => {
    // 探测 ipmitool；缺失时展示后端返回的中文提示
    detectIpmitool()
      .then(setIpmitool)
      .catch((e: unknown) => setIpmitoolError(String(e)));

    // 加载 profile 列表
    listProfiles()
      .then(setProfiles)
      .catch(() => setProfiles([]));
  }, []);

  return (
    <main style={{ fontFamily: "sans-serif", padding: "1.5rem", lineHeight: 1.6 }}>
      <h1>FRUBench</h1>
      <p>桌面端 FRU 操作工具（PR1 脚手架）</p>

      <section>
        <h2>ipmitool 探测</h2>
        {ipmitool ? (
          <ul>
            <li>路径：{ipmitool.path}</li>
            <li>来源：{ipmitool.source}</li>
            <li>版本：{ipmitool.version}</li>
          </ul>
        ) : ipmitoolError ? (
          <p style={{ color: "#c0392b" }}>{ipmitoolError}</p>
        ) : (
          <p>探测中…</p>
        )}
      </section>

      <section>
        <h2>可选 BMC Profile</h2>
        <ul>
          {profiles.map((p) => (
            <li key={p.id}>
              {p.display_name}（{p.id}）—— 默认 cipher {p.default_cipher}
            </li>
          ))}
        </ul>
      </section>
    </main>
  );
}
