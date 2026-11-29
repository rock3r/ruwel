import java.awt.event.ActionEvent;
import java.awt.event.FocusEvent;
import java.awt.event.FocusListener;
import javax.swing.*;
import javax.swing.plaf.basic.BasicListUI;

// The Swing side of docs/JEWEL_FINDINGS.md, "Focusing a selectable list with Tab sets its anchor but
// selects nothing". A JList (BasicListUI, Metal look and feel) with 10 rows and no selection. Focus gained
// is delivered to its focus listeners (as Tab would), then one BasicListUI action runs, from a fresh list
// each time. Compare with 38-first-key.txt, which Finding17FirstKeyTest writes for Jewel.
//
// Run it from the repository root with any JDK 11 or newer (no build needed):
//   java -Djava.awt.headless=true docs/jewel-findings/38-first-key-swing.java > docs/jewel-findings/38-first-key-swing.txt
public class FirstKeySwing {
    static String[][] KEYS = {
        {"Down", "selectNextRow"},
        {"Up", "selectPreviousRow"},
        {"Shift+Down", "selectNextRowExtendSelection"},
        {"Shift+Up", "selectPreviousRowExtendSelection"},
        {"Home", "selectFirstRow"},
        {"End", "selectLastRow"},
        {"Space", "addToSelection"},
    };

    static String snap(JList<String> l) {
        StringBuilder sb = new StringBuilder("[");
        int[] s = l.getSelectedIndices();
        for (int i = 0; i < s.length; i++) sb.append(i > 0 ? ", " : "").append(s[i]);
        return sb + "] lead=" + l.getLeadSelectionIndex() + " anchor=" + l.getAnchorSelectionIndex();
    }

    static JList<String> fresh(int mode) {
        String[] rows = new String[10];
        for (int i = 0; i < 10; i++) rows[i] = "Row " + i;
        JList<String> l = new JList<>(rows);
        l.setSelectionMode(mode);
        FocusEvent fe = new FocusEvent(l, FocusEvent.FOCUS_GAINED);
        for (FocusListener f : l.getFocusListeners()) f.focusGained(fe);
        return l;
    }

    public static void main(String[] a) throws Exception {
        UIManager.setLookAndFeel(UIManager.getCrossPlatformLookAndFeelClassName());
        System.out.println("headless=" + java.awt.GraphicsEnvironment.isHeadless()
            + " ui=" + new JList<String>().getUI().getClass().getName()
            + " BasicListUI=" + (new JList<String>().getUI() instanceof BasicListUI));
        int[] modes = {ListSelectionModel.MULTIPLE_INTERVAL_SELECTION, ListSelectionModel.SINGLE_SELECTION};
        String[] names = {"Multiple", "Single"};
        for (int m = 0; m < 2; m++) {
            System.out.println("-- " + names[m] + ": after focus = " + snap(fresh(modes[m])));
            for (String[] k : KEYS) {
                JList<String> l = fresh(modes[m]);
                Action act = l.getActionMap().get(k[1]);
                if (act == null) { System.out.println(names[m] + " | " + k[0] + " | no action " + k[1]); continue; }
                act.actionPerformed(new ActionEvent(l, ActionEvent.ACTION_PERFORMED, k[1]));
                System.out.println(names[m] + " | " + k[0] + " | " + snap(l));
            }
        }
    }
}
