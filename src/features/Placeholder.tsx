/** 占位页（后续 PR 实现）。 */
import { Card, Empty, Space, Tag, Typography } from "antd";

const { Text } = Typography;

export function Placeholder({ title, pr }: { title: string; pr: string }) {
  return (
    <Card className="paper-card" size="small">
      <Empty
        image={Empty.PRESENTED_IMAGE_SIMPLE}
        description={
          <Space direction="vertical" size={4}>
            <Text>{title}</Text>
            <Tag variant="filled">{pr} 实现</Tag>
          </Space>
        }
      />
    </Card>
  );
}
