package javax.microedition.m3g;

public class Material extends Object3D {
    public static final int AMBIENT = 1024;
    public static final int DIFFUSE = 2048;
    public static final int EMISSIVE = 4096;
    public static final int SPECULAR = 8192;
    public Material() {}
    public void setColor(int target, int argb) {}
    public void setVertexColorTrackingEnable(boolean enable) {}
}
