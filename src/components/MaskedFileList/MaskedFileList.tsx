import React, { useCallback, useEffect, useState } from 'react';
import { Card, List, Button, Space, Typography, Spin, Empty } from 'antd';
import { FileTextOutlined, ReloadOutlined, EyeOutlined } from '@ant-design/icons';
import * as api from '../../types/commands';
import MaskedFileViewer from '../MaskedFileViewer/MaskedFileViewer';

const { Text } = Typography;

interface Props {
  sessionId: string;
}

const MaskedFileList: React.FC<Props> = ({ sessionId }) => {
  const [files, setFiles] = useState<api.MaskedFileInfo[]>([]);
  const [loading, setLoading] = useState(true);
  const [selectedFile, setSelectedFile] = useState<api.MaskedFileInfo | null>(null);
  const [version, setVersion] = useState(0);

  const refresh = () => setVersion((v) => v + 1);

  const fetchFiles = useCallback(async () => {
    if (!sessionId) return;
    setLoading(true);
    try {
      const list = await api.getMaskedFiles(sessionId);
      setFiles(list);
    } catch {
      setFiles([]);
    } finally {
      setLoading(false);
    }
  }, [sessionId]);

  useEffect(() => {
    fetchFiles();
  }, [fetchFiles]);

  if (loading) {
    return (
      <Card title="脱敏文件" style={{ marginTop: 16 }}>
        <div style={{ textAlign: 'center', padding: 24 }}><Spin /></div>
      </Card>
    );
  }

  if (files.length === 0) {
    return (
      <Card title="脱敏文件" style={{ marginTop: 16 }}>
        <Empty description="暂无脱敏文件，请先应用脱敏" image={Empty.PRESENTED_IMAGE_SIMPLE} />
      </Card>
    );
  }

  return (
    <Card
      title={
        <Space>
          <FileTextOutlined />
          <Text strong>脱敏文件</Text>
        </Space>
      }
      extra={
        <Button size="small" icon={<ReloadOutlined />} onClick={fetchFiles}>
          刷新
        </Button>
      }
      style={{ marginTop: 16 }}
    >
      <List
        dataSource={files}
        renderItem={(file) => (
          <List.Item
            actions={[
              <Button
                size="small"
                icon={<EyeOutlined />}
                onClick={() => setSelectedFile(file)}
              >
                查看
              </Button>,
            ]}
          >
            <List.Item.Meta
              title={file.masked_name}
              description={
                <Text type="secondary" ellipsis style={{ maxWidth: 400 }}>
                  {file.original_path}
                </Text>
              }
            />
          </List.Item>
        )}
      />

      {selectedFile && (
        <div style={{ marginTop: 16 }}>
          <MaskedFileViewer
            key={selectedFile.file_id + '_' + version}
            file={selectedFile}
            sessionId={sessionId}
            onMappingUpdated={refresh}
          />
        </div>
      )}
    </Card>
  );
};

export default MaskedFileList;
