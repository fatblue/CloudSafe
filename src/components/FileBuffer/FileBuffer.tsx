import React from 'react';
import { Button, Card, List, Space, Tag, Typography, Empty, Alert } from 'antd';
import {
  DeleteOutlined,
  FileTextOutlined,
  SyncOutlined,
} from '@ant-design/icons';
import { useTranslation } from 'react-i18next';
import { useSessionStore } from '../../stores/sessionStore';
import { useFileStore } from '../../stores/fileStore';

const { Text } = Typography;

const statusColors: Record<string, string> = {
  Pending: 'default',
  Converting: 'processing',
  Done: 'success',
  Error: 'error',
};

const FileBuffer: React.FC = () => {
  const { t } = useTranslation();
  const { currentSessionId } = useSessionStore();
  const { sessionFiles, loading, error, removeFile, convertFiles, fetchSessionFiles } =
    useFileStore();

  React.useEffect(() => {
    if (currentSessionId) {
      fetchSessionFiles(currentSessionId);
    }
  }, [currentSessionId, fetchSessionFiles]);

  const handleConvert = async () => {
    if (!currentSessionId) return;
    await convertFiles(currentSessionId);
  };

  if (!currentSessionId) return null;

  return (
    <Card
      title={
        <Space>
          <FileTextOutlined />
          <Text strong>Session Files</Text>
        </Space>
      }
      extra={
        <Space>
          <Button
            type="primary"
            onClick={handleConvert}
            loading={loading}
            disabled={sessionFiles.length === 0}
            icon={<SyncOutlined />}
          >
            {t('file.convert')}
          </Button>
        </Space>
      }
    >
      {error && (
        <Alert message={error} type="error" showIcon style={{ marginBottom: 16 }} closable />
      )}

      {sessionFiles.length === 0 ? (
        <Empty description={t('common.empty')} image={Empty.PRESENTED_IMAGE_SIMPLE} />
      ) : (
        <List
          dataSource={sessionFiles}
          loading={loading}
          renderItem={(file) => (
            <List.Item
              actions={[
                <Button
                  type="text"
                  size="small"
                  danger
                  icon={<DeleteOutlined />}
                  onClick={() => removeFile(file.id)}
                />,
              ]}
            >
              <List.Item.Meta
                title={
                  <Space>
                    <Text ellipsis style={{ maxWidth: 300 }}>
                      {file.original_path.split('/').pop() ||
                        file.original_path.split('\\').pop()}
                    </Text>
                    <Tag color={statusColors[file.conversion_status] || 'default'}>
                      {file.conversion_status}
                    </Tag>
                  </Space>
                }
                description={file.original_hash.slice(0, 12) + '...'}
              />
            </List.Item>
          )}
        />
      )}
    </Card>
  );
};

export default FileBuffer;
