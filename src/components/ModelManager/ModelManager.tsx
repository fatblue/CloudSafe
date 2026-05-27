import React, { useEffect, useState, useCallback } from 'react';
import { Card, Button, Tag, Space, Alert, Spin, Typography } from 'antd';
import { DownloadOutlined, CheckCircleOutlined, ReloadOutlined } from '@ant-design/icons';
import { useTranslation } from 'react-i18next';
import * as api from '../../types/commands';

const { Text } = Typography;

const ModelManager: React.FC = () => {
  const { t } = useTranslation();
  const [status, setStatus] = useState<api.ModelStatus | null>(null);
  const [loading, setLoading] = useState(true);
  const [downloading, setDownloading] = useState(false);
  const [downloadError, setDownloadError] = useState<string | null>(null);
  const [downloadDone, setDownloadDone] = useState(false);

  const checkStatus = useCallback(async () => {
    setLoading(true);
    try {
      const s = await api.getModelStatus();
      setStatus(s);
    } catch {
      setStatus(null);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    checkStatus();
  }, [checkStatus]);

  const handleDownload = async () => {
    setDownloading(true);
    setDownloadError(null);
    setDownloadDone(false);
    try {
      await api.downloadModel();
      setDownloadDone(true);
      await checkStatus();
    } catch (err) {
      setDownloadError(String(err));
    } finally {
      setDownloading(false);
    }
  };

  if (loading) {
    return (
      <Card title={t('model.title')} style={{ marginTop: 16 }}>
        <div style={{ textAlign: 'center', padding: 16 }}>
          <Spin size="small" />
        </div>
      </Card>
    );
  }

  const available = status?.available ?? false;

  return (
    <Card title={t('model.title')} style={{ marginTop: 16 }}>
      {downloadDone && (
        <Alert
          message={t('model.downloaded')}
          type="success"
          showIcon
          style={{ marginBottom: 16 }}
          closable
          onClose={() => setDownloadDone(false)}
        />
      )}

      {downloadError && (
        <Alert
          message={`${t('model.download.failed')}: ${downloadError}`}
          type="error"
          showIcon
          style={{ marginBottom: 16 }}
          closable
          onClose={() => setDownloadError(null)}
        />
      )}

      <Space direction="vertical" style={{ width: '100%' }}>
        <Space>
          <Text strong>{t('model.title')}:</Text>
          {available ? (
            <Tag icon={<CheckCircleOutlined />} color="success">
              {t('model.available')}
            </Tag>
          ) : (
            <Tag color="warning">{t('model.unavailable')}</Tag>
          )}
        </Space>

        {status && (
          <Text type="secondary" style={{ fontSize: 12 }}>
            {status.model_dir}
          </Text>
        )}

        {!available && (
          <div>
            <Text type="secondary" style={{ display: 'block', marginBottom: 8 }}>
              NER 模型（基于 BERT）用于识别姓名、公司名、地址等敏感信息，需下载约 170MB 的 ONNX 模型文件。下载源已配置国内镜像（hf-mirror.com），也支持使用 RaNER 模型（用 export_raner.py 导出后放入模型目录）。
            </Text>
            <Button
              type="primary"
              onClick={handleDownload}
              loading={downloading}
              icon={downloading ? undefined : <DownloadOutlined />}
            >
              {downloading ? t('model.downloading') : t('model.download')}
            </Button>
          </div>
        )}

        {available && (
          <Space>
            <Button size="small" icon={<ReloadOutlined />} onClick={checkStatus}>
              {t('common.retry')}
            </Button>
          </Space>
        )}
      </Space>
    </Card>
  );
};

export default ModelManager;
