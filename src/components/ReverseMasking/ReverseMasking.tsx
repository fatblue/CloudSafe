import React from 'react';
import { Card, Button, Space, Typography, Alert, Spin, Row, Col } from 'antd';
import { SwapOutlined, DownloadOutlined } from '@ant-design/icons';
import { useTranslation } from 'react-i18next';
import { useSessionStore } from '../../stores/sessionStore';
import { useResultStore } from '../../stores/resultStore';

const { Text } = Typography;

const ReverseMasking: React.FC = () => {
  const { t } = useTranslation();
  const { currentSessionId } = useSessionStore();
  const {
    finalMaskedText,
    finalUnmaskedText,
    loading,
    error,
    reverseMask,
    generateFinal,
  } = useResultStore();

  React.useEffect(() => {
    if (currentSessionId && !finalMaskedText) {
      generateFinal(currentSessionId, true);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [currentSessionId]);

  if (!currentSessionId) return null;

  const handleReverse = async () => {
    await reverseMask(currentSessionId);
  };

  const handleExport = () => {
    if (!finalUnmaskedText) return;
    const blob = new Blob([finalUnmaskedText], { type: 'text/plain' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `cloudsafe-result-${Date.now()}.txt`;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
  };

  return (
    <Card
      title={t('step.reverse')}
      extra={
        <Space>
          <Button
            type="primary"
            onClick={handleReverse}
            loading={loading}
            icon={<SwapOutlined />}
          >
            {loading ? t('reverse.restoring') : t('reverse.restore')}
          </Button>
          <Button
            onClick={handleExport}
            disabled={!finalUnmaskedText}
            icon={<DownloadOutlined />}
          >
            {t('reverse.export')}
          </Button>
        </Space>
      }
    >
      {error && (
        <Alert message={error} type="error" showIcon style={{ marginBottom: 16 }} closable />
      )}

      {loading ? (
        <div style={{ textAlign: 'center', padding: 40 }}>
          <Spin size="large" />
        </div>
      ) : (
        <Row gutter={16}>
          <Col span={12}>
            <Card
              title={t('reverse.masked')}
              size="small"
              type="inner"
            >
              {finalMaskedText ? (
                <pre
                  style={{
                    whiteSpace: 'pre-wrap',
                    wordBreak: 'break-word',
                    maxHeight: 400,
                    overflow: 'auto',
                    background: '#fff7e6',
                    padding: 12,
                    borderRadius: 6,
                    fontSize: 13,
                    minHeight: 100,
                  }}
                >
                  {finalMaskedText}
                </pre>
              ) : (
                <Text type="secondary">{t('common.empty')}</Text>
              )}
            </Card>
          </Col>
          <Col span={12}>
            <Card
              title={t('reverse.restored')}
              size="small"
              type="inner"
            >
              {finalUnmaskedText ? (
                <pre
                  style={{
                    whiteSpace: 'pre-wrap',
                    wordBreak: 'break-word',
                    maxHeight: 400,
                    overflow: 'auto',
                    background: '#f6ffed',
                    padding: 12,
                    borderRadius: 6,
                    fontSize: 13,
                    minHeight: 100,
                  }}
                >
                  {finalUnmaskedText}
                </pre>
              ) : (
                <Text type="secondary">{t('common.empty')}</Text>
              )}
            </Card>
          </Col>
        </Row>
      )}
    </Card>
  );
};

export default ReverseMasking;
