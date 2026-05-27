import React from 'react';
import {
  Card,
  Button,
  Checkbox,
  Space,
  Typography,
  Alert,
  Spin,
  Empty,
} from 'antd';
import {
  DownloadOutlined,
  CheckSquareOutlined,
  MinusSquareOutlined,
} from '@ant-design/icons';
import { useTranslation } from 'react-i18next';
import { useSessionStore } from '../../stores/sessionStore';
import { useResultStore } from '../../stores/resultStore';

const { Text, Paragraph } = Typography;

const CaptureResult: React.FC = () => {
  const { t } = useTranslation();
  const { currentSessionId } = useSessionStore();
  const {
    turns,
    finalMaskedText,
    loading,
    error,
    fetchResults,
    toggleTurnSelection,
    selectAll,
    deselectAll,
    generateFinal,
  } = useResultStore();

  React.useEffect(() => {
    if (currentSessionId) {
      fetchResults(currentSessionId);
    }
  }, [currentSessionId, fetchResults]);

  if (!currentSessionId) return null;

  const selectedCount = turns.filter((t) => t.selected).length;

  const handleGenerate = async () => {
    await generateFinal(currentSessionId, true);
  };

  return (
    <Card
      title={t('step.capture')}
      extra={
        <Space>
          <Button
            size="small"
            onClick={() => selectAll(currentSessionId, turns)}
            icon={<CheckSquareOutlined />}
          >
            {t('result.select_all')}
          </Button>
          <Button
            size="small"
            onClick={() => deselectAll(currentSessionId, turns)}
            icon={<MinusSquareOutlined />}
          >
            {t('result.deselect_all')}
          </Button>
          <Button
            type="primary"
            onClick={handleGenerate}
            loading={loading}
            disabled={selectedCount === 0}
            icon={<DownloadOutlined />}
          >
            {t('result.generate')} ({selectedCount})
          </Button>
        </Space>
      }
    >
      {error && (
        <Alert message={error} type="error" showIcon style={{ marginBottom: 16 }} closable />
      )}

      {loading ? (
        <div style={{ textAlign: 'center', padding: 40 }}>
          <Spin />
        </div>
      ) : turns.length === 0 ? (
        <Empty description={t('common.empty')} image={Empty.PRESENTED_IMAGE_SIMPLE} />
      ) : (
        <>
          {turns.map((turn) => (
            <Card
              key={turn.id}
              size="small"
              style={{ marginBottom: 12 }}
              extra={
                <Checkbox
                  checked={turn.selected}
                  onChange={() => toggleTurnSelection(turn.id)}
                />
              }
              title={`Turn #${turn.turn_index + 1}`}
            >
              <div style={{ marginBottom: 8 }}>
                <Text strong style={{ color: '#1677ff' }}>
                  User:
                </Text>
                <Paragraph
                  style={{ margin: '4px 0 0', whiteSpace: 'pre-wrap' }}
                >
                  {turn.user_message}
                </Paragraph>
              </div>
              <div>
                <Text strong style={{ color: '#52c41a' }}>
                  AI:
                </Text>
                <Paragraph
                  style={{ margin: '4px 0 0', whiteSpace: 'pre-wrap' }}
                >
                  {turn.ai_message}
                </Paragraph>
              </div>
            </Card>
          ))}

          {finalMaskedText && (
            <Card
              title={t('reverse.masked')}
              size="small"
              type="inner"
              style={{ marginTop: 8 }}
            >
              <pre
                style={{
                  whiteSpace: 'pre-wrap',
                  wordBreak: 'break-word',
                  maxHeight: 300,
                  overflow: 'auto',
                  background: '#f5f5f5',
                  padding: 12,
                  borderRadius: 6,
                  fontSize: 13,
                }}
              >
                {finalMaskedText}
              </pre>
            </Card>
          )}
        </>
      )}
    </Card>
  );
};

export default CaptureResult;
