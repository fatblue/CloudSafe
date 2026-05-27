import React from 'react';
import { Button, Card, Space, Typography } from 'antd';
import { FolderOpenOutlined } from '@ant-design/icons';
import { useTranslation } from 'react-i18next';
import { useSessionStore } from '../../stores/sessionStore';
import { useFileStore } from '../../stores/fileStore';

const { Text } = Typography;

const FileBrowser: React.FC = () => {
  const { t } = useTranslation();
  const { currentSessionId } = useSessionStore();
  const { buffer, addToBuffer, removeFromBuffer, clearBuffer, addFilesToSession } =
    useFileStore();

  const handleSelectFiles = async () => {
    try {
      // Tauri v2 dialog API
      const { open } = await import('@tauri-apps/plugin-dialog');
      const selected = await open({
        multiple: true,
        filters: [
          {
            name: 'Documents',
            extensions: [
              'pdf', 'docx', 'doc', 'xlsx', 'xls', 'pptx',
              'txt', 'html', 'htm', 'md', 'rtf', 'csv', 'tsv',
            ],
          },
        ],
      });
      if (selected) {
        const paths = Array.isArray(selected) ? selected : [selected];
        addToBuffer(paths);
      }
    } catch {
      // Tauri dialog not available in browser dev mode
      // Fallback: show input prompt for path
      const path = window.prompt('Enter file path (dev mode):');
      if (path) addToBuffer([path]);
    }
  };

  const handleAddToSession = async () => {
    if (!currentSessionId || buffer.length === 0) return;
    await addFilesToSession(currentSessionId, buffer);
  };

  return (
    <Card
      title={
        <Space>
          <FolderOpenOutlined />
          <Text strong>{t('file.buffer')}</Text>
        </Space>
      }
      extra={
        <Space>
          <Button onClick={handleSelectFiles} icon={<FolderOpenOutlined />}>
            {t('file.add')}
          </Button>
          <Button
            type="primary"
            onClick={handleAddToSession}
            disabled={buffer.length === 0 || !currentSessionId}
          >
            {t('common.confirm')}
          </Button>
        </Space>
      }
    >
      {buffer.length === 0 ? (
        <Text type="secondary">{t('common.empty')}</Text>
      ) : (
        buffer.map((path, i) => (
          <div
            key={i}
            style={{
              display: 'flex',
              justifyContent: 'space-between',
              padding: '4px 0',
            }}
          >
            <Text ellipsis style={{ flex: 1 }}>
              {path}
            </Text>
            <Button
              type="link"
              size="small"
              danger
              onClick={() => removeFromBuffer(path)}
            >
              {t('file.remove')}
            </Button>
          </div>
        ))
      )}
      {buffer.length > 0 && (
        <Button type="link" size="small" onClick={clearBuffer} style={{ marginTop: 8 }}>
          {t('file.clear')}
        </Button>
      )}
    </Card>
  );
};

export default FileBrowser;
