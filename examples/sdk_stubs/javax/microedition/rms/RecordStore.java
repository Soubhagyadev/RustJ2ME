package javax.microedition.rms;

public class RecordStore {
    public static RecordStore openRecordStore(String name, boolean createIfNecessary) throws RecordStoreException { return null; }
    public void closeRecordStore() throws RecordStoreException {}
    public int addRecord(byte[] data, int offset, int numBytes) throws RecordStoreException { return 1; }
    public void setRecord(int recordId, byte[] newData, int offset, int numBytes) throws RecordStoreException {}
    public byte[] getRecord(int recordId) throws RecordStoreException { return null; }
    public int getNumRecords() throws RecordStoreException { return 0; }
}
