import React, { useState } from 'react';
import {
  Card,
  Button,
  Table,
  Input,
  Tag,
  Space,
  Typography,
  Alert,
  Spin,
} from 'antd';
import { ScanOutlined, CheckOutlined } from '@ant-design/icons';
import { useTranslation } from 'react-i18next';
import { useSessionStore } from '../../stores/sessionStore';
import { useSanitizerStore } from '../../stores/sanitizerStore';

const { Text } = Typography;

const categoryColors: Record<string, string> = {
  PHONE_NUMBER: 'blue',
  EMAIL: 'green',
  ID_NUMBER: 'red',
  BANK_CARD: 'orange',
  PASSPORT: 'purple',
  LICENSE_PLATE: 'cyan',
  IP_ADDRESS: 'geekblue',
  PERSON: 'magenta',
  LOCATION: 'gold',
  ORGANIZATION: 'lime',
};

const MaskingView: React.FC = () => {
  const { t } = useTranslation();
  const { currentSessionId } = useSessionStore();
  const {
    mapping,
    maskedText,
    maskedOutputDir,
    maskedFiles,
    scanning,
    applying,
    error,
    scan,
    updatePlaceholder,
    applyMasking,
  } = useSanitizerStore();

  const [editingKey, setEditingKey] = useState<string | null>(null);
  const [editingValue, setEditingValue] = useState('');

  const handleScan = () => {
    if (currentSessionId) scan(currentSessionId);
  };

  const handleApply = async () => {
    if (currentSessionId) await applyMasking(currentSessionId);
  };

  const startEdit = (original: string, currentPlaceholder: string) => {
    setEditingKey(original);
    setEditingValue(currentPlaceholder);
  };

  const saveEdit = (original: string) => {
    if (editingValue.trim()) {
      updatePlaceholder(original, editingValue.trim());
    }
    setEditingKey(null);
  };

  const columns = [
    {
      title: t('masking.original'),
      dataIndex: 'original',
      key: 'original',
      ellipsis: true,
      width: 200,
    },
    {
      title: t('masking.category'),
      dataIndex: 'category',
      key: 'category',
      width: 130,
      render: (cat: string) => (
        <Tag color={categoryColors[cat] || 'default'}>{cat}</Tag>
      ),
    },
    {
      title: t('masking.placeholder'),
      dataIndex: 'placeholder',
      key: 'placeholder',
      width: 200,
      render: (_: string, record: { original: string; placeholder: string }) => {
        const isEditing = editingKey === record.original;
        return isEditing ? (
          <Input
            size="small"
            value={editingValue}
            onChange={(e) => setEditingValue(e.target.value)}
            onPressEnter={() => saveEdit(record.original)}
            onBlur={() => saveEdit(record.original)}
            autoFocus
          />
        ) : (
          <Text
            style={{ cursor: 'pointer' }}
            onClick={() => startEdit(record.original, record.placeholder)}
          >
            {record.placeholder}
          </Text>
        );
      },
    },
    {
      title: 'Source',
      dataIndex: 'source',
      key: 'source',
      width: 80,
      render: (source: string) => <Tag>{source}</Tag>,
    },
  ];

  const dataSource = Object.values(mapping).map((entry, idx) => ({
    key: entry.original + idx,
    original: entry.original,
    category: entry.category,
    placeholder: entry.placeholder,
    source: entry.source,
  }));

  return (
    <Card
      title={t('step.mask')}
      extra={
        <Space>
          <Button onClick={handleScan} loading={scanning} icon={<ScanOutlined />}>
            {scanning ? t('masking.scanning') : t('masking.scan')}
          </Button>
          <Button
            type="primary"
            onClick={handleApply}
            loading={applying}
            disabled={dataSource.length === 0}
            icon={<CheckOutlined />}
          >
            {t('masking.apply')}
          </Button>
        </Space>
      }
    >
      {error && (
        <Alert message={error} type="error" showIcon style={{ marginBottom: 16 }} closable />
      )}

      {scanning ? (
        <div style={{ textAlign: 'center', padding: 40 }}>
          <Spin size="large" />
          <br />
          <Text type="secondary">{t('masking.scanning')}</Text>
        </div>
      ) : dataSource.length === 0 && !maskedText ? (
        <Alert message={t('common.empty')} type="info" showIcon />
      ) : (
        <>
          <Table
            dataSource={dataSource}
            columns={columns}
            pagination={false}
            size="small"
            scroll={{ y: 300 }}
            style={{ marginBottom: 16 }}
          />

          {maskedText && (
              <Alert
                message={`已保存到: ${maskedOutputDir}`}
                description={
                  <ul style={{ margin: 0, paddingLeft: 20 }}>
                    {maskedFiles.map((f: string) => <li key={f}>{f}</li>)}
                  </ul>
                }
                type="success"
                showIcon
                style={{ marginBottom: 12 }}
                closable
              />
          )}
        </>
      )}
    </Card>
  );
};

export default MaskingView;
