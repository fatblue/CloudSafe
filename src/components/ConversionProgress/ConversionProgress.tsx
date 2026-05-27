import React from 'react';
import { Card, Steps, Tag, Space, Button, Alert } from 'antd';
import { ReloadOutlined } from '@ant-design/icons';
import { useTranslation } from 'react-i18next';
import { useSessionStore } from '../../stores/sessionStore';
import { useFileStore } from '../../stores/fileStore';

const ConversionProgress: React.FC = () => {
  const { t } = useTranslation();
  const { currentSessionId } = useSessionStore();
  const { sessionFiles, convertFiles } = useFileStore();

  const handleConvert = async () => {
    if (!currentSessionId) return;
    await convertFiles(currentSessionId);
  };

  if (!currentSessionId || sessionFiles.length === 0) return null;

  const erroredFiles = sessionFiles.filter(
    (f) => String(f.conversion_status).startsWith('Error'),
  );
  const doneCount = sessionFiles.filter(
    (f) => f.conversion_status === 'Done',
  ).length;

  return (
    <Card title={t('file.convert')} style={{ marginTop: 16 }}>
      {erroredFiles.length > 0 && (
        <Alert
          type="error"
          message={`${erroredFiles.length} file(s) failed to convert`}
          style={{ marginBottom: 16 }}
          action={
            <Button size="small" onClick={handleConvert}>
              <ReloadOutlined /> {t('common.retry')}
            </Button>
          }
        />
      )}

      <Steps
        direction="vertical"
        size="small"
        current={-1}
        items={sessionFiles.map((file) => {
          const filename =
            file.original_path.split('/').pop() ||
            file.original_path.split('\\').pop();
          const isError = String(file.conversion_status).startsWith('Error');
          const isDone = file.conversion_status === 'Done';
          const isConverting = file.conversion_status === 'Converting';
          const errorMsg = isError
            ? String(file.conversion_status).replace('Error:', '')
            : '';
          return {
            title: filename,
            status: isDone
              ? 'finish'
              : isError
                ? 'error'
                : isConverting
                  ? 'process'
                  : 'wait',
            description: isDone ? (
              <Space>
                <Tag color="success">完成</Tag>
                {doneCount}/{sessionFiles.length}
              </Space>
            ) : isError ? (
              <Tag color="error" title={errorMsg}>转换失败</Tag>
            ) : isConverting ? (
              <Tag color="processing">{t('file.converting')}</Tag>
            ) : (
              <Tag>{t('common.loading')}</Tag>
            ),
          };
        })}
      />
    </Card>
  );
};

export default ConversionProgress;
