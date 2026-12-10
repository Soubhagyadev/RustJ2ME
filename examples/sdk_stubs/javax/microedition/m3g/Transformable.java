package javax.microedition.m3g;

public abstract class Transformable extends Object3D {
    public void setTranslation(float tx, float ty, float tz) {}
    public void translate(float tx, float ty, float tz) {}
    public void setScale(float sx, float sy, float sz) {}
    public void setOrientation(float angle, float ax, float ay, float az) {}
    public void postRotate(float angle, float ax, float ay, float az) {}
    public void setTransform(Transform t) {}
}
